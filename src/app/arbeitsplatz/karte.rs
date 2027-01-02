use super::*;
use crate::atelier::{
    lage::{umriss, Hoehenbezug, Lage},
    raum::{dachvergleich, relief::Umgebung},
    Punkt,
};
use serde_json::Value;
mod einpassung;

#[derive(Default)]
pub(super) struct Karte {
    pub offen: bool,
    pub raster: bool,
    pub dach: bool,
    z_modell: Option<f64>,
    z_raster: Option<f64>,
    beleg: String,
    pub(super) osm: bool,
    umfeld: bool,
    teil: Option<einpassung::Werkzeug>,
    pub entwurf: Option<Lage>,
    stand: Option<(String, Option<Lage>)>,
    zoom: f32,
    pan: Vec2,
}
fn innen(p: Pos2, r: &[Pos2]) -> bool {
    r.iter()
        .zip(r.iter().cycle().skip(1))
        .filter(|(a, b)| {
            (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
        })
        .count()
        % 2
        == 1
}
fn hoehen(v: &Value) -> String {
    let h = &v["raster_m"]["differenz_p10_p50_p90"];
    if let (Some(a), Some(b), Some(c)) = (h[0].as_f64(), h[1].as_f64(), h[2].as_f64()) {
        format!("Oberfläche über Gelände · P10 {a:.2} m · Median {b:.2} m · P90 {c:.2} m")
    } else {
        "Keine gesicherte Rasterdeckung im Umriss".into()
    }
}
fn neue_lage(id: &str) -> Lage {
    Lage {
        id: id.to_owned(),
        faktor: 1.,
        ..Default::default()
    }
}
impl Karte {
    pub(super) fn wechseln(&mut self, m: &Modell) {
        self.offen = !self.offen;
        self.aktualisieren(m);
    }
    fn aktualisieren(&mut self, m: &Modell) {
        self.stand = Some((m.adresse.clone(), m.lage.clone()));
        self.entwurf = m.lage.clone();
        let z = m.lage.as_ref().and_then(|l| l.hoehenbezug.as_ref());
        self.z_modell = z.map(|p| p.modell_z);
        self.z_raster = z.map(|p| p.raster_z);
        self.beleg = z.map_or_else(String::new, |p| p.beleg.clone());
        self.teil = None;
        self.umfeld = self.entwurf.is_none();
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
    }
    pub(super) fn zeigen(&mut self, ui: &mut Ui, m: &mut Modell, b: &mut Blatt, edit: bool) {
        if self
            .stand
            .as_ref()
            .is_none_or(|(a, l)| a != &m.adresse || l != &m.lage)
        {
            self.aktualisieren(m);
        }
        let Some(ort) = &m.ort else {
            self.offen = false;
            return;
        };
        let adresse = &ort["treffer"];
        let obj = m.gebaeude();
        let osm = ort["osm"].as_array().map(Vec::as_slice).unwrap_or_default();
        let k = b.ebene.min(m.ebenen.len() - 1);
        let mut neu = None;
        let mut entfernen = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(&m.adresse, 15.));
            if let (Some(x), Some(y)) = (adresse["ost"].as_f64(), adresse["nord"].as_f64()) {
                ui.label(txt(format!("ETRS89 / UTM 32N · E {x:.2} · N {y:.2}")));
            }
            if ui.button(crate::sprache::t("Schließen")).clicked() {
                self.offen = false;
            }
        });
        if let Some(h) = ort["hoehen"]["gelände_am_adresspunkt"].as_f64() {
            ui.horizontal_wrapped(|ui| {
                ui.label(txt(crate::sprache::satz!(
                    "Gelände am Adresspunkt {h:.2} m · Raster {} m",
                    ort["hoehen"]["auflösung_m"]
                )));
                if ort["hoehen"]["datensatz"] == "0.5m" {
                    ui.hyperlink_to(
                        crate::sprache::t("Befliegung November 2013"),
                        "https://natur-raum.provinz.bz.it/de/solar-tirol",
                    );
                }
            });
        } else {
            ui.label(txt("Gelände am Adresspunkt offen."));
        }
        if obj.is_empty() {
            for err in ort["offen"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s.as_str())
            {
                ui.label(txt(err).color(WARNUNG));
            }
            return;
        }
        let current = self.entwurf.as_ref().map_or("", |v| &v.id);
        let anbau = |id: &str| {
            m.staffeln
                .iter()
                .any(|s| !s.gebaeude.is_empty() && s.gebaeude == id)
        };
        let mut auswahl = None;
        let mut uebernahme = None;
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("kartenwahl")
                .width(187.)
                .selected_text(if current.is_empty() {
                    crate::sprache::t("Umriss auswählen").into()
                } else {
                    current.to_owned()
                })
                .show_ui(ui, |ui| {
                    for (i, p) in obj.iter().enumerate() {
                        if let Some(id) = p["id"].as_str() {
                            if anbau(id){ui.label(txt(crate::sprache::satz!("{} · Anbau · {id}",i+1)).color(TEAL));continue;}
                            if ui
                                .selectable_label(
                                    current == id,
                                    format!("{} · {} m² · {}", i + 1, p["flaeche_m2"], id),
                                )
                                .clicked()
                            {
                                if current != id {
                                    auswahl = Some(neue_lage(id));
                                }
                            }
                        }
                    }
                });
            if ui.checkbox(&mut self.raster, crate::sprache::t("Oberflächenhöhen")).changed() { self.dach=false; }
            if m.lage.is_some() && self.entwurf==m.lage && m.einheit=="m" && self.teil.is_none(){
                if ui.checkbox(&mut self.dach, crate::sprache::t("Dachvergleich")).on_hover_text(crate::sprache::t("Oberfläche aus dem amtlichen Raster mit den Dachflächen des Modells vergleichen")).changed(){
                    self.raster=false;
                }
            }else{
                self.dach=false;
            }
            if !osm.is_empty() {
                ui.checkbox(&mut self.osm, "OpenStreetMap").on_hover_text(
                    ort["osm_hinweis"].as_str().unwrap_or(
                        "Unabhängiger Vergleich mit den OSM-Gebäudekonturen. Kein Aufmaß.",
                    ),
                );
            }
            if self.teil.is_none() && m.lage==self.entwurf && Umgebung::vorhanden(m){
                for (text,ob) in [("Gelände in 3D",false),("Oberfläche in 3D",true)]{
                    if ui.button(text).clicked(){
                        self.offen=false;
                        b.relief(ob);
                    }
                }
            }
            if ui.button(crate::sprache::t("Einpassen")).clicked() {
                self.umfeld = false;
                self.zoom = 1.;
                self.pan = Vec2::ZERO;
            }
            if ui.button(crate::sprache::t("Umfeld")).clicked() {
                self.umfeld = true;
                self.zoom = 1.;
                self.pan = Vec2::ZERO;
            }
            if ui.small_button("−").clicked() {
                self.zoom = (self.zoom / 1.35).max(0.35);
            }
            if ui.small_button("+").clicked() {
                self.zoom = (self.zoom * 1.35).min(18.);
            }
        });
        if let Some(l) = auswahl {
            self.teil = None;
            self.dach = false;
            self.entwurf = Some(l);
        }
        let aktiv = self
            .entwurf
            .as_ref()
            .and_then(|l| obj.iter().find(|p| p["id"].as_str() == Some(&l.id)));
        if let Some(aktiv) = aktiv {
            ui.horizontal_wrapped(|ui|{
                ui.label(txt(hoehen(aktiv))).on_hover_text(crate::sprache::t("Oberfläche über Gelände im Gebäudeumriss. Bewuchs kann die Werte beeinflussen. Keine Messung der einzelnen Geschosse."));
                if edit && m.lage.is_some() && self.entwurf==m.lage && m.einheit=="m"&& self.teil.is_none() && ui.button(crate::sprache::t("Teil einpassen …")).clicked(){self.teil=Some(Default::default());}
            });
        }
        let mut pruefung = None;
        if self.dach && self.teil.is_none() {
            if let Some(l) = m
                .lage
                .as_ref()
                .filter(|l| Some(*l) == self.entwurf.as_ref())
            {
                match dachvergleich::berechnen(m, l) {
                    Ok(d) => {
                        ui.horizontal_wrapped(|ui|{
                            ui.label(bold(if d.fest{crate::sprache::t("Dach mit Höhenbezug")}else{crate::sprache::t("Dachform · absolute Höhe offen")},13.).color(TEAL)).on_hover_text(d.bezug);
                            ui.label(txt(crate::sprache::satz!("{} von {} Punkten · RMS {:.2} m · Median absolut {:.2} m · max. {:.2} m",d.anzahl,d.proben.len(),d.rms_m,d.median_abs_m,d.max_abs_m)));
                        });
                        ui.label(txt(if d.fest{
                            crate::sprache::satz!("Z-Versatz aus Bezugspunkt {:+.2} m. Raster minus Dach. Baumkronen, Aufbauten und Datenstand prüfen.",d.versatz_m)
                        }else{
                            crate::sprache::satz!("Für den Formvergleich ist der Medianversatz {:+.2} m abgezogen. Keine Höhenmessung. Punkt für Einzelwerte berühren.",d.versatz_m)
                        }));
                        if d.umrisse.len() > 1 {
                            ui.collapsing(crate::sprache::t("Vergleich je Umriss"), |ui| {
                                for u in &d.umrisse {
                                    let name = m
                                        .staffeln
                                        .iter()
                                        .find(|s| s.gebaeude == u.id)
                                        .map_or("Hauptumriss", |s| s.name.as_str());
                                    ui.label(bold(
                                        crate::sprache::satz!(
                                            "{name} · {} von {} Punkten",
                                            u.anzahl,
                                            u.vorhanden
                                        ),
                                        13.,
                                    ));
                                    if let (Some(r), Some(h)) = (u.rms_m, u.max_abs_m) {
                                        ui.label(txt(crate::sprache::satz!(
                                            "Gemeinsamer Bezug · RMS {r:.3} m · max. {h:.3} m"
                                        )));
                                    } else {
                                        ui.label(
                                            txt("Keine gültigen Dachpunkte für diesen Umriss.")
                                                .color(WARNUNG),
                                        );
                                    }
                                }
                            });
                        }
                        if !d.flaechen.is_empty() {
                            ui.collapsing(crate::sprache::t("Neigung der einzelnen Dachflächen"),|ui|{
                                ui.label(txt("Robuste Ebenenanpassung an die Oberflächenzellen. Rund ein Fünftel bleibt zur Kontrolle außen vor. Keine automatische Maßänderung."));
                                for f in &d.flaechen{
                                    ui.label(bold(crate::sprache::satz!("{} · {} Zellen, davon {} zur Kontrolle", f.name,f.rasterzellen,f.kontrolle),12.5));
                                    if let Some(n)=&f.neigung {
                                        ui.label(txt(crate::sprache::satz!("Modell {:.1} % · Raster {:.1} % · lokaler Höhenrest {:+.2} m · 90 % der Kontrollabweichungen zur Rasterebene bis {:.2} m",n.modell_prozent,n.raster_prozent,n.versatz_nach_bezug_m,n.p90_kontrolle_m)));
                                    }else{ui.label(txt("Fläche zu schmal oder zu wenige verteilte Rasterzellen für eine Neigung."));}
                                }
                            });
                        }
                        pruefung = Some(d);
                    }
                    Err(e) => {
                        ui.label(txt(e).color(WARNUNG));
                    }
                }
                if edit {
                    ui.collapsing(crate::sprache::t("Höhenbezug des Modells"),|ui|{
                        ui.label(txt("Gib die Koten desselben Punktes in Metern ein. Die zweite muss zum Höhenbezug des Rasters passen. Modell und Karte bleiben unverändert."));
                        Grid::new("hoehenabgleich").num_columns(2).show(ui,|ui|{
                            feld(ui,"Modell-Z",&mut self.z_modell);
                            feld(ui,"Z im Rasterbezug",&mut self.z_raster);
                        });
                        ui.add(TextEdit::singleline(&mut self.beleg).hint_text(crate::sprache::t("Bezugspunkt, Messbeleg und Höhensystem")));
                        let vorgabe=self.z_modell.zip(self.z_raster).map(|(modell_z,raster_z)| Hoehenbezug{modell_z,raster_z,beleg:self.beleg.trim().into()});
                        ui.horizontal_wrapped(|ui|{
                            if ui.add_enabled(vorgabe.is_some()&& !self.beleg.trim().is_empty() && l.hoehenbezug!=vorgabe,Button::new(crate::sprache::t("Bezug übernehmen"))).clicked(){
                                neu=Some(Lage{hoehenbezug:vorgabe,..l.clone()});
                            }
                            if l.hoehenbezug.is_some() && ui.button(crate::sprache::t("Höhenbezug lösen")).clicked(){
                                neu=Some(Lage{hoehenbezug:None,..l.clone()});
                            }
                        });
                    });
                }
            }
        }
        let reserve = if self.teil.is_some() {
            190.
        } else if self.dach {
            74.
        } else if self.entwurf.is_some() {
            157.
        } else {
            74.
        };
        let h = ui
            .available_height()
            .min(ui.clip_rect().bottom() - ui.cursor().min.y);
        let (r, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), (h - reserve).max(205.)),
            Sense::click_and_drag(),
        );
        if response.dragged() {
            self.pan += response.drag_delta();
        }
        if response.hovered() {
            let z = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
            let vorher = self.zoom;
            self.zoom = (self.zoom * (z * 0.003).exp()).clamp(0.15, 20.);
            if let Some(cursor) = response.hover_pos() {
                self.pan += (cursor - r.center() - self.pan) * (1. - self.zoom / vorher.max(0.001));
            }
        }
        let mut bounds = Rect::NOTHING;
        for g in obj.iter().filter(|o| {
            self.umfeld
                || aktiv.is_none()
                || aktiv.is_some_and(|v| v["id"] == o["id"])
                || o["id"].as_str().is_some_and(anbau)
        }) {
            for [x, y] in umriss(g) {
                bounds.extend_with(pos2(x as f32, y as f32));
            }
        }
        if !bounds.is_finite() || bounds.is_negative() {
            bounds = Rect::from_center_size(Pos2::ZERO, vec2(80., 80.));
        }
        let s = ((r.width() - 72.).max(60.) / (bounds.width() + 5.))
            .min((r.height() - 26.).max(36.) / (bounds.height() + 5.))
            * self.zoom;
        let p = ui.painter_at(r);
        let zentrum = r.center() + self.pan - bounds.center().to_vec2() * s;
        let at = |[x, y]: Punkt| zentrum + vec2(x as f32, y as f32) * s;
        p.rect_filled(r, 0, Color32::from_rgb(240, 244, 246));
        for n in -20..=20 {
            let d = n as f64 * 10.;
            for (a, b) in [([d, -200.], [d, 200.]), ([-200., d], [200., d])] {
                p.line_segment([at(a), at(b)], Stroke::new(0.55f32, EDGE));
            }
        }
        let mut ziel = None;
        for (i, g) in obj.iter().enumerate() {
            let Some(id) = g["id"].as_str() else { continue };
            let aktiv = self.entwurf.as_ref().is_some_and(|l| l.id == id) || anbau(id);
            let pts: Vec<_> = umriss(g).into_iter().map(at).collect();
            if pts.len() < 3 {
                continue;
            }
            if self.raster {
                for sample in g["raster_m"]["x_y_dom_minus_dgm"]
                    .as_array()
                    .into_iter()
                    .flatten()
                {
                    if let (Some(x), Some(y), Some(z)) =
                        (sample[0].as_f64(), sample[1].as_f64(), sample[2].as_f64())
                    {
                        let centrum = at([x, y]);
                        let t = (z as f32 / 20.).clamp(0., 1.);
                        p.rect_filled(
                            Rect::from_center_size(centrum, Vec2::splat(s * 2.85)),
                            1.,
                            Color32::from_rgb(
                                (218. - 160. * t) as u8,
                                (234. - 97. * t) as u8,
                                (236. - 94. * t) as u8,
                            ),
                        );
                        if s > 9. {
                            p.text(
                                centrum,
                                Align2::CENTER_CENTER,
                                format!("{z:.1}"),
                                sem(10.),
                                if t > 0.63 { WHITE } else { INK },
                            );
                        }
                    }
                }
            }
            let a = Rect::from_points(&pts);
            if self.teil.is_none()
                && !aktiv
                && response.clicked()
                && response
                    .interact_pointer_pos()
                    .is_some_and(|v| innen(v, &pts))
            {
                ziel = Some(neue_lage(id));
            }
            p.add(Shape::closed_line(
                pts,
                Stroke::new(
                    if aktiv { 2.8f32 } else { 1.4f32 },
                    if aktiv { TEAL } else { SUB },
                ),
            ));
            let label = a.center_top() + vec2(0., 12.);
            if a.width() > 15. && a.height() > 17. {
                p.circle_filled(label, 9., if aktiv { TEAL } else { WHITE });
                p.text(
                    label,
                    Align2::CENTER_CENTER,
                    format!("{}", i + 1),
                    sem(11.),
                    if aktiv { WHITE } else { INK },
                );
            }
        }
        let violett = Color32::from_rgb(112, 73, 170);
        if self.osm {
            for entry in osm {
                let pts: Vec<_> = umriss(entry).into_iter().map(at).collect();
                if pts.len() >= 3 {
                    p.add(Shape::closed_line(pts, Stroke::new(1.45f32, violett)));
                }
            }
        }
        if let Some(ref l) = self.entwurf {
            for w in m.waende.iter().filter(|w| w.ebene == k) {
                p.line_segment(
                    [at(l.punkt(w.a)), at(l.punkt(w.b))],
                    Stroke::new(1.7f32, WARNUNG),
                );
            }
        }
        if let Some(d) = pruefung {
            for wert in d.proben {
                let c = at(wert.karte);
                let rad = (s * 1.25).clamp(3.2, 17.);
                let farbe = match wert.differenz {
                    Some(x) if x > 0. => Color32::from_rgb(183, 76, 15),
                    Some(_) => Color32::from_rgb(0, 104, 161),
                    None => SUB,
                };
                let staerke = wert
                    .differenz
                    .map_or(0.45, |v| 0.28 + 0.72 * (v.abs() as f32 / 1.5).clamp(0., 1.));
                p.circle_filled(c, rad, farbe.gamma_multiply(staerke));
                if rad > 12. {
                    let t = wert.differenz.map_or("–".into(), |z| format!("{z:+.1}"));
                    p.text(
                        c,
                        Align2::CENTER_CENTER,
                        t,
                        sem(10.),
                        if staerke > 0.60 { WHITE } else { INK },
                    );
                }
                if response
                    .hover_pos()
                    .is_some_and(|q| q.distance(c) < rad.max(5.))
                {
                    let z = wert.dach.map_or("offen".into(), |z| format!("{z:.2} m"));
                    let rest = wert
                        .differenz
                        .map_or("Keine Deckung".into(), |z| format!("Rest {z:+.2} m"));
                    response.clone().on_hover_text(crate::sprache::satz!("Modell X {:.2} · Y {:.2} · Dach Z {z}\nOberfläche {:.2} m · Gelände {:.2} m · {} Rasterzellen\n{rest}",wert.lokal[0],wert.lokal[1],wert.dom,wert.dgm,wert.zellen));
                }
            }
        }
        let adresspunkte = ort["weitere_adresspunkte"].as_array().into_iter().flatten();
        for q in adresspunkte {
            let (Some(x), Some(y), Some(n)) = (
                q["xy"][0].as_f64(),
                q["xy"][1].as_f64(),
                q["nummer"].as_str(),
            ) else {
                continue;
            };
            let pos = at([x, y]);
            p.circle_filled(pos, 5.5, WHITE);
            p.circle_stroke(pos, 4., Stroke::new(1.8f32, NAVY));
            if self.teil.is_none() && !self.dach {
                p.text(pos + vec2(7., -4.), Align2::LEFT_BOTTOM, n, sem(12.), NAVY);
            }
        }
        let a = at([0., 0.]);
        p.circle_filled(a, 7., WHITE);
        p.circle_filled(a, 4.8, RED);
        if self.teil.is_none() && !self.dach {
            if let Some(n) = adresse["nummer"].as_str() {
                p.text(a + vec2(8., -5.), Align2::LEFT_BOTTOM, n, sem(13.), RED);
            }
        }
        p.text(
            r.right_top() + vec2(-20., 12.),
            Align2::CENTER_TOP,
            "N",
            sem(12.),
            INK,
        );
        p.arrow(
            r.right_top() + vec2(-20., 51.),
            vec2(0., -23.),
            Stroke::new(1.9f32, INK),
        );
        let skala = if s > 11. { 2. } else { 10. };
        let org = r.left_bottom() + vec2(18., -16.);
        p.line_segment([org, org + vec2(skala * s, 0.)], Stroke::new(2.0f32, INK));
        p.text(
            org - vec2(0., 4.),
            Align2::LEFT_BOTTOM,
            format!("{skala} m"),
            sem(12.),
            INK,
        );
        if ziel.is_some() {
            self.entwurf = ziel;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(txt("Hausnummer").color(RED));
            ui.label(txt("Kartengebäude").color(TEAL));
            if self.osm && !osm.is_empty() {
                ui.label(txt("OSM · generalisiert").color(violett));
            }
            ui.label(txt(crate::sprache::satz!("Modell · {}", m.ebenen[k].name)).color(WARNUNG));
            if self.dach {
                ui.label(txt("+ Raster höher").color(Color32::from_rgb(183, 76, 15)));
                ui.label(txt("− Raster tiefer").color(Color32::from_rgb(0, 104, 161)));
            }
        });
        if self.teil.is_some() && (!edit || self.entwurf != m.lage) {
            self.teil = None;
        }
        if let (Some(t), Some(l)) = (&mut self.teil, &m.lage) {
            let (fertig, entwurf) = t.zeigen(ui, m, l, k, &p, &response, zentrum, s);
            if fertig {
                self.teil = None;
                uebernahme = entwurf;
            }
        } else if let Some(l) = &mut self.entwurf {
            ui.horizontal_wrapped(|ui| {
                for (label, v) in ["Ost", "Süd"].into_iter().zip(&mut l.ursprung) {
                    ui.label(txt(label));
                    ui.add(DragValue::new(v).speed(0.1).suffix(" m"));
                }
                ui.label(txt("Drehung"));
                ui.add(
                    DragValue::new(&mut l.winkel)
                        .speed(0.2)
                        .range(-360.0..=360.0)
                        .suffix("°"),
                );
                if m.einheit == "relativ" {
                    ui.label(txt("Bildfaktor"));
                    ui.add(
                        DragValue::new(&mut l.faktor)
                            .speed(0.015)
                            .range(0.00001..=10000.),
                    );
                }
            });
            if let Some((rms, max, n)) = l.vergleich(m, k) {
                ui.label(txt(crate::sprache::satz!(
                    "{n} Umrissecken zur nächsten Kartenkante · RMS {rms:.2} m · max. {max:.2} m"
                )));
            }
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    TextEdit::singleline(&mut l.grund)
                        .desired_width(230.)
                        .hint_text(crate::sprache::t("Beleg der Zuordnung")),
                );
                if ui
                    .add_enabled(
                        edit && l.pruefen(m).is_ok(),
                        Button::new(crate::sprache::t("Zuordnung merken")),
                    )
                    .on_hover_text(crate::sprache::t(
                        "Bewahrt die Einpassung als Ansicht. Am Modell ändern sich keine Maße.",
                    ))
                    .clicked()
                {
                    neu = Some(l.clone());
                }
                if edit && m.lage.is_some() && ui.button(crate::sprache::t("Lösen")).clicked() {
                    entfernen = true;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(
                crate::sprache::t("Gemeindenverband und Land Südtirol"),
                "https://natur-raum.provinz.bz.it/de/geodienste-nutzen",
            );
            if !osm.is_empty() {
                if ort["osm_hinweis"].is_string() {
                    ui.hyperlink_to("OpenFreeMap", "https://openfreemap.org/");
                    ui.hyperlink_to("© OpenMapTiles", "https://www.openmaptiles.org/");
                }
                ui.hyperlink_to(
                    crate::sprache::t("© OpenStreetMap-Mitwirkende"),
                    "https://www.openstreetmap.org/copyright",
                );
            }
        });
        if let Some(stand) = uebernahme {
            *m = stand;
        } else if entfernen {
            m.lage = None;
            self.entwurf = None;
        } else if let Some(l) = neu {
            m.lage = Some(l);
        }
    }
}
