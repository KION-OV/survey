//! Die räumliche Prüfung benutzt die Modellflächen und deren Tiefenprüfung.
//! Eine Vermutung bleibt eine Markierung, auch beim Blick durch die Fassade.
use super::*;
use crate::atelier::begehung::{anker, Begehung};
use crate::design::{bold, txt};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Ziel {
    Bauteil(usize, Option<usize>),
    Treppe(usize),
}

type Bezug = BTreeMap<usize, (Ziel, String)>;

fn treppen_id(i: usize) -> usize {
    DECKE - 1 - i
}

fn bezuege(m: &Modell, b: &Begehung, i: usize, stand: &str) -> Bezug {
    let mut aus = Bezug::new();
    if i >= b.ergebnis.stiegen.len()
        || b.bezug(i).0 != stand
        || b.wahl(i).is_some_and(|z| z.verworfen)
    {
        return aus;
    }
    for id in b.bezug(i).1 {
        if let Some(q) = anker(m, id) {
            let ix = q.loch.map_or(q.wand, |j| OEFFNUNG + 1024 * q.wand + j);
            let name = &m.ebenen[m.waende[q.wand].ebene].name;
            aus.insert(
                ix,
                (Ziel::Bauteil(q.wand, q.loch), format!("{id} · {name}")),
            );
        }
    }
    for &nr in b.modelltreppen(i) {
        if let Some(t) = m.treppen.get(nr - 1) {
            aus.insert(
                treppen_id(nr - 1),
                (
                    Ziel::Treppe(nr - 1),
                    format!(
                        "Treppe {nr} · {} → {}",
                        m.ebenen[t.ebene].name,
                        m.ebenen[t.ebene + 1].name
                    ),
                ),
            );
        }
    }
    aus
}

/// Beim Öffnen eine der plausiblen Blickrichtungen an der Fassade wählen.
/// Die Bewertung benutzt die Tiefenprüfung desselben Modells. Die Sicht
/// am Aufnahmeort und ein gemessener Kamerastand folgen daraus nicht.
fn ausrichten(m: &Modell, front: f32, ziele: &Bezug, erster: Option<usize>) -> (f32, f32) {
    let mut s = Szene::kamera(0., 1., 0., 1.);
    s.keller = true;
    s.geometrie(m, &Blatt::default(), false, false, false);
    let mut beste = (front + 0.24, 0.2);
    if s.dreiecke.is_empty() {
        return beste;
    }
    let mut punkte = 0.;
    let winkel = [
        0.24,
        -0.24,
        0.58,
        -0.58,
        0.,
        std::f32::consts::PI + 0.24,
        std::f32::consts::PI - 0.24,
    ];
    for w in winkel {
        let dreh = front + w;
        let blick = if w.abs() < 0.1 { 0.075_f32 } else { 0.20_f32 };
        let (sin, cos) = dreh.sin_cos();
        let (e, b) = blick.sin_cos();
        let proj = Szene::kamera(sin, cos, e, b);
        s.bounds = Rect::NOTHING;
        for d in &mut s.dreiecke {
            d.p = d.welt.map(|p| proj.proj(p));
            for [x, y, _] in d.p {
                s.bounds.extend_with(pos2(x, y));
            }
        }
        let (_, ids) = raster([278, 155], &s, 1., Vec2::ZERO, 0.2, true);
        let mut flaeche = BTreeMap::<usize, usize>::new();
        for id in ids {
            if (OEFFNUNG..DETAIL).contains(&id) && ziele.contains_key(&id) {
                *flaeche.entry(id).or_default() += 1;
            }
        }
        // Die Zahl unterscheidbarer Öffnungen zählt mehr als die Größe
        // einer einzigen Glasfläche. Den ersten Zugang bevorzugen.
        let wert = flaeche
            .iter()
            .map(|(id, anzahl)| {
                let gewicht = if Some(*id) == erster { 3. } else { 1. };
                gewicht
                    * (((*anzahl as f32) / 12.).min(1.) + (*anzahl as f32).sqrt().min(20.) * 0.02)
            })
            .sum::<f32>();
        if wert > punkte {
            beste = (dreh, blick);
            punkte = wert;
        }
    }
    beste
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Umfang {
    #[default]
    Gebaeude,
    Auswahl,
    Laeufe,
}

struct Kontur {
    id: usize,
    punkte: [Pos2; 4],
}

impl Kontur {
    // Nur ein gestrichelter Hinweis an der Wandachse, ohne Fläche im
    // Tiefenbild. Insbesondere kein zweites Türblatt über einem Ausbau.
    fn zeigen(&self, p: &Painter, r: Rect, maus: Option<Pos2>) -> bool {
        let punkte = self.punkte.map(|q| r.min + q.to_vec2() * r.size());
        let mut nahe = false;
        for (&a, &b) in punkte.iter().zip(punkte.iter().cycle().skip(1)) {
            let delta = b - a;
            if delta.length_sq() < 1e-4 {
                continue;
            }
            if let Some(pos) = maus {
                let fuss = a + delta * ((pos - a).dot(delta) / delta.length_sq()).clamp(0., 1.);
                nahe |= pos.distance(fuss) < 4.;
            }
            // Den Strich am Seitenrand abschneiden, auch beim Heranzoomen.
            let laenge = delta.length();
            let anzahl = (laenge / 7.).ceil().clamp(1., 500.) as usize;
            for k in 0..anzahl {
                let seg = [
                    a + delta * (k as f32 / anzahl as f32),
                    a + delta * ((k as f32 + 0.64) / anzahl as f32),
                ];
                p.line_segment(seg, (3., Color32::WHITE));
                p.line_segment(seg, (1.6, Color32::from_rgb(0, 93, 106)));
            }
        }
        nahe
    }
}

fn aussparung(m: &Modell, ziel: Ziel) -> Option<[V; 4]> {
    let Ziel::Bauteil(w, Some(j)) = ziel else {
        return None;
    };
    let wand = &m.waende[w];
    let o = &wand.oeffnungen[j];
    let stil = m
        .ausbau
        .as_ref()
        .map(|a| a.stil(&o.id, &o.art, wand.ebene))
        .unwrap_or_default();
    let art = if stil.art.is_empty() {
        o.art.as_str()
    } else {
        stil.art.as_str()
    };
    if !matches!(art, "Offen" | "Öffnung") || m.wandhoehe(wand).is_none() {
        return None;
    }
    let links = wand.punkt(o.ab);
    let rechts = wand.punkt(o.ab + o.breite);
    let z = m.wandfuss(wand)? + o.bruestung?;
    let oben = z + o.hoehe?;
    Some([
        punkt(links, z),
        punkt(rechts, z),
        punkt(rechts, oben),
        punkt(links, oben),
    ])
}

fn kamera(m: &Modell, b: &Begehung, i: usize, ziele: &Bezug) -> (f32, f32) {
    let treppe = !b.modelltreppen(i).is_empty();
    let normal = b.bezug(i).1.iter().find_map(|id| {
        let q = anker(m, id)?;
        let w = &m.waende[q.wand];
        let pl = m.platten(w.ebene).ok()?;
        match q.loch.and_then(|n| w.oeffnungen.get(n)) {
            Some(o) => schatten::aussen(w, o, &pl),
            None => schatten::aussenseite(w, 0., w.laenge(), &pl),
        }
    });
    let front = normal.map(|n| n[0].atan2(n[1]) as f32).unwrap_or(0.35);
    if treppe {
        (front + 0.52, 0.61)
    } else {
        let erster = b
            .bezug(i)
            .1
            .iter()
            .filter_map(|id| anker(m, id))
            .find_map(|q| q.loch.map(|j| OEFFNUNG + 1024 * q.wand + j));
        if erster.is_some() {
            ausrichten(m, front, ziele, erster)
        } else {
            (front + 0.24, 0.2)
        }
    }
}

#[derive(Default)]
pub(crate) struct Ansicht {
    stand: String,
    bild: Option<TextureHandle>,
    pixel: Vec<usize>,
    verdeckt: Vec<bool>,
    blick: Option<(f32, f32)>,
    umfang: Umfang,
    deckend: bool,
    konturen: Vec<Kontur>,
    offen: String,
    sichtliste: String,
    beschriftung: String,
}

struct Ausschnitt {
    sz: [usize; 2],
    richtung: (f32, f32),
    umfang: Umfang,
    deckend: bool,
}

struct Bild {
    farben: ColorImage,
    pixel: Vec<usize>,
    verdeckt: Vec<bool>,
    sichtbar: BTreeSet<usize>,
    konturen: Vec<Kontur>,
    fehlend: Vec<String>,
}

fn farbton(d: &Dreieck, ziel: Ziel) -> Color32 {
    let grund = match ziel {
        Ziel::Treppe(_) => Color32::from_rgb(241, 147, 37),
        Ziel::Bauteil(_, Some(_)) => Color32::from_rgb(0, 164, 168),
        Ziel::Bauteil(_, None) => Color32::from_rgb(46, 125, 155),
    };
    let n = kreuz(minus(d.welt[1], d.welt[0]), minus(d.welt[2], d.welt[0]));
    let licht = dot(n, [-0.37, 0.64, 0.74]).abs() / dot(n, n).sqrt().max(1e-10);
    farbe(grund, 0.68 + 0.42 * licht)
}

fn zeichnen(m: &Modell, ziele: &Bezug, opt: Ausschnitt) -> Option<Bild> {
    let (sin, cos) = opt.richtung.0.sin_cos();
    let (e, b) = opt.richtung.1.sin_cos();
    let mut s = Szene::kamera(sin, cos, e, b);
    s.keller = true;
    s.geometrie(m, &Blatt::default(), false, false, false);
    if s.dreiecke.is_empty() {
        return None;
    }
    let gruppen: BTreeMap<_, _> = s
        .treppengruppen
        .iter()
        .map(|(i, k)| (*k, treppen_id(*i)))
        .collect();
    let mut rahmen = Rect::NOTHING;
    let mut vorhanden = BTreeSet::new();
    for d in &mut s.dreiecke {
        if d.id == DECKE {
            if let Some(id) = gruppen.get(&d.gruppe) {
                d.id = *id;
            }
        }
        if let Some((ziel, _)) = ziele.get(&d.id) {
            vorhanden.insert(d.id);
            for [x, y, _] in d.p {
                rahmen.extend_with(pos2(x, y));
            }
            d.farbe = farbton(d, *ziel);
        } else {
            // Die Bezugsteile heben sich auch von gleichfarbigen Fassaden ab.
            let g =
                (0.22 * d.farbe.r() as f32 + 0.68 * d.farbe.g() as f32 + 0.10 * d.farbe.b() as f32)
                    * 0.82;
            d.farbe = Color32::from_rgb((g + 29.) as u8, (g + 36.) as u8, (g + 41.) as u8);
        }
    }
    let mut grenzen = Vec::new();
    let mut fehlend = Vec::new();
    for (&id, (ziel, name)) in ziele {
        if vorhanden.contains(&id) {
            continue;
        }
        if let Some(punkte) = aussparung(m, *ziel) {
            let punkte = punkte.map(|p| {
                let [x, y, _] = s.proj(p);
                let ort = pos2(x, y);
                rahmen.extend_with(ort);
                ort
            });
            grenzen.push((id, punkte));
        } else {
            fehlend.push(name.clone());
        }
    }
    let solo = opt.umfang == Umfang::Laeufe;
    if solo {
        s.dreiecke.retain(|d| vorhanden.contains(&d.id));
        if s.dreiecke.is_empty() {
            return None;
        }
    }
    if opt.umfang != Umfang::Gebaeude && (!vorhanden.is_empty() || !grenzen.is_empty()) {
        let rand = (rahmen.width().max(rahmen.height()) * if solo { 0.06 } else { 0.16 })
            .max(s.bounds.width().max(s.bounds.height()) * 0.006);
        s.bounds = rahmen.expand(rand);
    }
    let px = 0.46;
    let (f, offset) = bildlage(opt.sz, s.bounds, 1., Vec2::ZERO, px);
    let rel = vec2(opt.sz[0] as f32, opt.sz[1] as f32);
    let konturen = grenzen
        .into_iter()
        .map(|(id, punkte)| Kontur {
            id,
            punkte: punkte.map(|p| ((p.to_vec2() * f + offset) / rel).to_pos2()),
        })
        .collect();
    let render = |s: &Szene| raster(opt.sz, s, 1., Vec2::ZERO, px, true);
    let (mut farben, mut pixel) = render(&s);
    let sichtbar = pixel
        .iter()
        .filter(|id| vorhanden.contains(*id))
        .copied()
        .collect::<BTreeSet<_>>();
    let mut verdeckt = vec![false; pixel.len()];
    if !solo && !opt.deckend && !vorhanden.is_empty() {
        // Zugeordnete Wände können ihrerseits die markierten Türen oder
        // Läufe verdecken. Den jeweils vordersten Punkt jeder Gruppe
        // ermitteln, ohne die Sichtzählung des ganzen Gebäudes zu ändern.
        let rang = |ziel: Ziel| match ziel {
            Ziel::Bauteil(_, None) => 0u8,
            Ziel::Bauteil(_, Some(_)) => 1,
            Ziel::Treppe(_) => 2,
        };
        let gruppen = vorhanden
            .iter()
            .map(|id| rang(ziele[id].0))
            .collect::<BTreeSet<_>>();
        s.dreiecke.retain(|d| vorhanden.contains(&d.id));
        for gruppe in gruppen {
            s.dreiecke.retain(|d| rang(ziele[&d.id].0) >= gruppe);
            let (innen, ids) = render(&s);
            for (k, &id) in ids.iter().enumerate() {
                if id == NICHTS || id == pixel[k] {
                    continue;
                }
                verdeckt[k] = true;
                pixel[k] = id;
                let f = innen.pixels[k];
                let t = if (k % opt.sz[0] + k / opt.sz[0]) % 10 < 3 {
                    0.64
                } else {
                    0.10
                };
                let mischen = |v: u8| (v as f32 * (1. - t) + t * 253.) as u8;
                farben.pixels[k] =
                    Color32::from_rgb(mischen(f.r()), mischen(f.g()), mischen(f.b()));
            }
        }
    }
    Some(Bild {
        farben,
        pixel,
        verdeckt,
        sichtbar,
        konturen,
        fehlend,
    })
}

impl Ansicht {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        m: &Modell,
        b: &Begehung,
        i: usize,
        stand: &str,
        h: f32,
    ) -> Option<Ziel> {
        let mut ziele = bezuege(m, b, i, stand);
        if ziele.is_empty() {
            ui.label(crate::sprache::t(
                "Für diesen Hinweis ist im aktuellen Modell kein Bauteil zugeordnet.",
            ));
            return None;
        }
        if m.ebenen.iter().any(|e| e.z.is_none()) {
            ui.label(crate::sprache::t("Für die räumliche Ansicht fehlen noch Geschosshöhen. Die Lage kannst du im Grundriss prüfen."));
            return None;
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.umfang, Umfang::Gebaeude, crate::sprache::t("Gebäude"));
            ui.selectable_value(&mut self.umfang, Umfang::Auswahl, crate::sprache::t("Näher"));
            if !b.modelltreppen(i).is_empty(){
                ui.selectable_value(&mut self.umfang, Umfang::Laeufe, crate::sprache::t("Nur Treppen"));
            }
            ui.separator();
            if self.umfang!=Umfang::Laeufe{
                let mut durch = !self.deckend;
                if ui.checkbox(&mut durch, crate::sprache::t("Verdeckte zeigen"))
                    .on_hover_text(crate::sprache::t("Schraffierte Flächen liegen hinter anderen Bauteilen. Die Markierung hebt Öffnungen vor Wänden und Treppen vor Öffnungen hervor."))
                    .changed(){self.deckend=!durch;}
            }
            if ui.small_button(crate::sprache::t("Gegenseite")).on_hover_text(crate::sprache::t("Um 180° drehen")).clicked(){
                let w=self.blick.get_or_insert_with(||kamera(m,b,i,&ziele));
                w.0=(w.0+std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
            }
            if ui
                .small_button(crate::sprache::t("Ausrichten"))
                .on_hover_text(crate::sprache::t("Eine Richtung mit möglichst vielen sichtbaren Öffnungen wählen. Bei Treppen schräg auf den Eingang blicken."))
                .clicked()
            {
                self.blick = None;
            }
        });
        let (r, maus) =
            ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
        let p = ui.painter_at(r);
        p.rect_filled(r, 6., PAPER);
        let mut winkel = self.blick.unwrap_or_else(|| kamera(m, b, i, &ziele));
        if self.umfang == Umfang::Laeufe {
            ziele.retain(|_, (ziel, _)| matches!(*ziel, Ziel::Treppe(_)));
        }
        let bewegt = maus.dragged();
        if bewegt {
            let d = maus.drag_delta();
            winkel.0 = (winkel.0 + d.x * 0.012).rem_euclid(std::f32::consts::TAU);
            winkel.1 = (winkel.1 + d.y * 0.012).clamp(-1.5, 1.53);
        }
        self.blick = Some(winkel);
        let px = (if bewegt {
            0.65_f32
        } else {
            ui.ctx().pixels_per_point().clamp(1.0, 1.8)
        })
        .min(1250. / r.width().max(h));
        let sz = [(r.width() * px).max(4.) as usize, (h * px).max(4.) as usize];
        let k = format!(
            "{stand} {ziele:?} {winkel:?} {sz:?} {:?} {}",
            self.umfang, self.deckend
        );
        if k != self.stand {
            self.stand = k;
            self.bild = None;
            self.beschriftung.clear();
            if let Some(bild) = zeichnen(
                m,
                &ziele,
                Ausschnitt {
                    sz,
                    richtung: winkel,
                    umfang: self.umfang,
                    deckend: self.deckend,
                },
            ) {
                self.bild = Some(ui.ctx().load_texture(
                    "survey-stiegen",
                    bild.farben,
                    TextureOptions::LINEAR,
                ));
                self.pixel = bild.pixel;
                self.verdeckt = bild.verdeckt;
                self.konturen = bild.konturen;
                self.offen.clear();
                let laeufe = self.umfang == Umfang::Laeufe;
                let anzahl = ziele.len() - bild.fehlend.len() - self.konturen.len();
                self.beschriftung = if laeufe {
                    if ziele.len() == 1 {
                        "Eine gezeichnete Treppe ohne Gebäudehülle".into()
                    } else {
                        format!("{} gezeichnete Treppen ohne Gebäudehülle", ziele.len())
                    }
                } else if anzahl == 0 {
                    "Keine zugeordnete Bauteilfläche im Modell".into()
                } else if anzahl == 1 {
                    if bild.sichtbar.is_empty() {
                        "Bauteil aus dieser Richtung verdeckt".into()
                    } else {
                        "Bauteil aus dieser Richtung sichtbar".into()
                    }
                } else {
                    format!(
                        "{} von {} Bauteilen aus dieser Richtung sichtbar",
                        bild.sichtbar.len(),
                        anzahl
                    )
                };
                self.sichtliste = ziele
                    .iter()
                    .map(|(id, (_, name))| {
                        let status = if bild.fehlend.contains(name) {
                            "3D-Geometrie fehlt"
                        } else if self.konturen.iter().any(|k| k.id == *id) {
                            "Nur Kontur"
                        } else if bild.sichtbar.contains(id) {
                            "Sichtbar"
                        } else {
                            "Verdeckt"
                        };
                        format!("{name} · {status}")
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                if !bild.fehlend.is_empty() {
                    self.offen = format!("Ohne 3D-Geometrie · {}", bild.fehlend.join(", "));
                }
            }
        }
        let Some(tex) = self.bild.as_ref() else {
            ui.label(crate::sprache::t(
                "Für die 3D-Ansicht fehlen Bauteile mit Höhenangaben.",
            ));
            return None;
        };
        p.image(
            tex.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        ui.label(bold(self.beschriftung.as_str(), 13.).color(TEAL))
            .on_hover_text(&self.sichtliste);
        if !self.offen.is_empty() {
            ui.label(txt(&self.offen).color(WARNUNG));
        }
        if self.umfang == Umfang::Laeufe {
            ui.label(txt("Ziehen dreht die Treppen. Anklicken öffnet das Ausgangsgeschoss. Gezeigte Steigungen und Breiten sind Modellwerte.").color(SUB));
        } else {
            let farben = if b.modelltreppen(i).is_empty() {
                "Türkis zeigt Öffnungen, Blau die zugeordneten Wände."
            } else {
                "Türkis zeigt Öffnungen, Blau die Wände, Ocker die gezeichneten Treppen."
            };
            ui.label(
                txt(crate::sprache::satz!(
                    "Ziehen dreht das Gebäude. {farben} Schraffierte Teile sind verdeckt."
                ))
                .color(SUB),
            );
        }
        let mut rand = None;
        if !self.konturen.is_empty() {
            let namen = self
                .konturen
                .iter()
                .filter_map(|p| ziele.get(&p.id).map(|t| t.1.as_str()))
                .collect::<Vec<_>>()
                .join(", ");
            let hinweis = if self.deckend {
                "Offen ohne eigene Fläche"
            } else {
                "Gestrichelt · offene Aussparung an der Wandachse"
            };
            ui.label(txt(format!("{hinweis} · {namen}")).color(SUB));
            if !self.deckend {
                for k in &self.konturen {
                    if k.zeigen(
                        &p,
                        r,
                        maus.hover_pos().filter(|pos| r.contains(*pos) && !bewegt),
                    ) {
                        rand = Some(k.id);
                    }
                }
            }
        }
        let pos = maus.hover_pos().filter(|pos| r.contains(*pos) && !bewegt)?;
        let uv = (pos - r.min) / r.size();
        let x = (uv.x * sz[0] as f32) as usize;
        let y = (uv.y * sz[1] as f32) as usize;
        if x >= sz[0] || y >= sz[1] {
            return None;
        }
        let n = y * sz[0] + x;
        let id = rand.unwrap_or(*self.pixel.get(n)?);
        let (ziel, name) = ziele.get(&id)?;
        let klick = maus.clicked();
        let text = if rand.is_some() {
            "Kontur an der Wandachse · "
        } else if self.verdeckt[n] {
            "verdeckt · "
        } else {
            ""
        };
        maus.on_hover_text(crate::sprache::satz!("{name} · {text}im Grundriss öffnen"));
        klick.then_some(*ziel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atelier::{kamerabild, Ebene, Treppe, Wand};
    #[test]
    fn verdeckte_treppe_bleibt_ein_modellbezug() {
        let mut m = crate::atelier::begehung::tests::begehung();
        m.ebenen[0].hoehe = Some(3.);
        m.ebenen.push(Ebene {
            name: "OG".into(),
            z: Some(3.),
            hoehe: Some(2.6),
            ..Default::default()
        });
        m.waende.push(Wand {
            id: "Vorn".into(),
            a: [0., 6.],
            b: [8., 6.],
            dicke: Some(0.25),
            hoehe: Some(4.),
            ..Default::default()
        });
        m.treppen.push(Treppe {
            linie: vec![[2., 2.], [5., 2.]],
            breite: 1.,
            steigungen: 12,
            quelle: "Test".into(),
            ..Default::default()
        });
        let tor = &mut m.waende[0].oeffnungen[0];
        tor.art = "Öffnung".into();
        tor.hoehe = Some(2.2);
        tor.bruestung = Some(0.);
        let m = m
            .stiege_zuordnen(
                "Testlauf",
                1,
                vec!["Vorn".into(), "E".into()],
                vec![1],
                "Innen",
                false,
            )
            .unwrap();
        let stand = kamerabild::stand(&m);
        let b = &m.begehungen[0];
        let ziele = bezuege(&m, b, 0, &stand);
        let bild = |deckend| {
            zeichnen(
                &m,
                &ziele,
                Ausschnitt {
                    sz: [360, 250],
                    richtung: (0., 0.),
                    umfang: Umfang::Gebaeude,
                    deckend,
                },
            )
            .unwrap()
        };
        assert_eq!(bild(true).sichtbar, BTreeSet::from([1]));
        assert!(!bild(true).pixel.contains(&treppen_id(0)));
        let offen = bild(false);
        assert_eq!(offen.konturen.len(), 1);
        assert_eq!(offen.konturen[0].id, OEFFNUNG);
        assert!(!offen.pixel.contains(&OEFFNUNG));
        assert!(offen
            .pixel
            .iter()
            .zip(&offen.verdeckt)
            .any(|(&id, &v)| id == treppen_id(0) && v));
        let mut solo = ziele.clone();
        solo.retain(|_, (ziel, _)| matches!(*ziel, Ziel::Treppe(_)));
        let treppe = zeichnen(
            &m,
            &solo,
            Ausschnitt {
                sz: [360, 250],
                richtung: (0.3, 0.5),
                umfang: Umfang::Laeufe,
                deckend: false,
            },
        )
        .unwrap();
        assert_eq!(treppe.sichtbar, BTreeSet::from([treppen_id(0)]));
        assert!(treppe
            .pixel
            .iter()
            .all(|id| *id == NICHTS || *id == treppen_id(0)));
        assert!(bezuege(&m, b, 0, "früher").is_empty());
        assert_eq!(stand, kamerabild::stand(&m));
    }
}
