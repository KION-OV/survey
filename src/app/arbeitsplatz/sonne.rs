//! Standort und Uhrzeit der geometrischen Direktlichtstudie.
use super::*;
use crate::atelier::{
    raum::schatten::Fenster,
    sonne::{Korrektur, Ort, Studie},
};
#[derive(Default)]
pub(super) struct Bedienung {
    id: String,
    nord: Option<f64>,
    lon: Option<f64>,
    lat: Option<f64>,
    zone: Option<f64>,
    quelle: String,
    nachbar: String,
    dach: Option<f64>,
    grund: String,
    meldung: String,
    fehler: bool,
    filter: String,
}
fn feldlicht(ui: &mut Ui, f: &Fenster, n: usize) {
    let manche = f.direkt.map_or_else(
        || "offen".into(),
        |d| format!("{:.0} % direkt in der Öffnung", 100. * d as f64 / n as f64),
    );
    ui.label(
        RichText::new(format!("{} · {manche}", f.kennung))
            .strong()
            .color(TEAL),
    );
    ui.label(txt(format!("{} · {}", f.status, f.beleg)));
    if let (Some(h), Some(z)) = (f.bruestung, f.hoehe) {
        ui.label(txt(crate::sprache::satz!(
            "Unterkante {h:.2} m · Sturz {:.2} m ab Wandfuß",
            h + z
        )));
    }
    if let (Some(a), Some(b)) = (f.direkt_m2, f.brutto_m2) {
        ui.label(txt(crate::sprache::satz!("{a:.2} von {b:.2} m² Bruttoöffnung direkt besonnt")))
            .on_hover_text(crate::sprache::t("Modellwerte in der Wandebene. Rahmen und Pfosten sind enthalten. Die geschlossene Brüstung ist abgezogen."));
    }
    if let Some(az) = f.nordazimut {
        ui.label(txt(crate::sprache::satz!("Außenrichtung {az:.1}° ab Nord")));
    }
    if !f.schattenbild.is_empty() {
        let breite = ui.available_width().min(190.);
        let hx = (f.hoehe.unwrap_or(1.) / f.breite) as f32;
        let dx = breite.min(116. / hx);
        let (r, _) = ui.allocate_exact_size(vec2(dx, dx * hx), Sense::hover());
        let p = ui.painter();
        let k = f.schattenbild.len() as f32;
        for (i, s) in f.schattenbild.iter().enumerate() {
            for (j, h) in s.chars().enumerate() {
                let farbe = match h {
                    '.' => Color32::from_rgb(246, 192, 87),
                    'E' => Color32::from_rgb(65, 84, 108),
                    'N' => TEAL,
                    'G' => Color32::from_rgb(168, 142, 107),
                    _ => Color32::from_rgb(108, 150, 99),
                };
                let z = r.size() / k;
                p.rect_filled(
                    Rect::from_min_size(r.min + z * vec2(j as f32, i as f32), z).shrink(0.35),
                    0,
                    farbe,
                );
            }
        }
        let pct = |k: usize| 100. * k as f64 / n as f64;
        ui.label(txt(crate::sprache::satz!(
            "A → B · Gelb direkt · Blau am Haus {:.0} %",
            pct(f.selbst)
        )));
        for (wer, anzahl) in &f.weitere {
            let art = match wer.as_str() {
                "Gelände" => "Braun",
                "Weitere Oberflächen" => "Grün",
                _ => "Türkis",
            };
            ui.label(txt(crate::sprache::satz!(
                "{art} · {wer} · zusätzlich {:.0} %",
                pct(*anzahl)
            )));
        }
    }
    if f.dicke_offen {
        let s = match f.wandtiefe_im_modell_m {
            Some(t) => format!("Wanddicke offen. Außenfläche im Bild {:.1} cm vor der Achse. Laibung am Bau prüfen.",t*50.),
            None => "Wanddicke offen. Nur die Achsfläche wirft Schatten.".into(),
        };
        ui.label(txt(s).color(WARNUNG));
    } else if let Some(t) = f.wanddicke_m {
        ui.label(txt(crate::sprache::satz!(
            "Wandmaß {t:.3} m · Prüfung ab Achse. Einbaulage am Bau prüfen."
        )));
    }
}
fn auswahl(ui: &mut Ui, m: &Modell, b: &mut Blatt) {
    use crate::atelier::raum::Blick;
    let Some(o) = b
        .objekt(m)
        .and_then(|w| b.loch.and_then(|j| w.oeffnungen.get(j)))
    else {
        return;
    };
    let Some((f, n)) = b.befund().ergebnis.as_ref().and_then(|v| {
        v.fenster
            .iter()
            .find(|f| f.kennung == o.id)
            .map(|f| (f.clone(), v.punkte_pro_oeffnung))
    }) else {
        return;
    };
    ui.separator();
    feldlicht(ui, &f, n);
    ui.horizontal_wrapped(|ui|{
        b.ausschnitt_taste(ui,m);
        if matches!(b.pruefblick,Blick::Strahl(_)){
            if ui.button(crate::sprache::t("Strahl aus")).clicked(){b.ausschnitt_setzen(m,Blick::Modell);}
        }else if !f.ursachen.is_empty() && ui.button(crate::sprache::t("Prüfstrahl")).on_hover_text(crate::sprache::t("Zeigt den größten zusätzlichen Schatten aus dem Umfeld oder die stärkste Eigenverschattung.")).clicked(){
            b.ausschnitt_setzen(m,Blick::Strahl(None));
        }
    });
    let haupt = f
        .ursachen
        .iter()
        .find(|a| a.umgebung)
        .or_else(|| f.ursachen.first());
    let aktiv = match &b.pruefblick {
        Blick::Strahl(Some(x)) => f.ursachen.iter().find(|u| &u.name == x),
        Blick::Strahl(None) => haupt,
        _ => None,
    };
    if let Some(u) = aktiv {
        ui.label(
            bold(
                crate::sprache::satz!("{} · {} von {n} Punkten", u.name, u.anzahl),
                12.5,
            )
            .color(TEAL),
        );
        ui.label(txt(crate::sprache::satz!(
            "Prüfstrahl · Zeile {} · Spalte {} · {:.2} m bis zum Treffer im Modell",
            u.zeile,
            u.spalte,
            u.laenge_m
        )));
    } else if matches!(b.pruefblick, Blick::Strahl(_)) {
        ui.label(txt("Zu diesem Zeitpunkt kein entsprechender Treffer.").color(WARNUNG));
    }
    if !f.ursachen.is_empty() {
        ui.collapsing(crate::sprache::t("Was wirft den Schatten?"),|ui|{
            ui.label(txt("Wähle die Ursache für einen Prüfstrahl. Die Strecke verläuft von einem Punkt auf der Wandachse in Richtung Sonne. Ein Hindernis am eigenen Haus zählt zuerst."));
            for u in &f.ursachen{
                let an=aktiv.is_some_and(|v|v.name==u.name);
                let art=if u.umgebung{"Umfeld"}else{"Haus"};
                let s=format!("{} · {} von {n} · {}",art,u.anzahl,u.name);
                if ui.add(Button::new(s).selected(an).wrap()).on_hover_text(crate::sprache::t("Im Modell nachverfolgen")).clicked(){
                    b.ausschnitt_setzen(m,if an{Blick::Modell}else{Blick::Strahl(Some(u.name.clone()))});
                }
            }
        });
    }
    ui.separator();
}
fn datum(ui: &mut Ui, s: &mut Studie) {
    let (d, t) = s.zeit.split_once('T').unwrap_or((&s.zeit, ""));
    let (mut tag, mut zeit) = (d.to_owned(), t.to_owned());
    ui.horizontal_wrapped(|ui| {
        ui.label(txt("Datum"));
        let t = TextEdit::singleline(&mut tag)
            .desired_width(91.)
            .hint_text(crate::sprache::t("JJJJ-MM-TT"));
        ui.add(t).on_hover_text(crate::sprache::t("Jahr-Monat-Tag"));
        ui.add(
            TextEdit::singleline(&mut zeit)
                .desired_width(48.)
                .hint_text("HH:MM"),
        )
        .on_hover_text(crate::sprache::t("Ortszeit"));
    });
    let mut wert = zeit
        .split_once(':')
        .and_then(|(a, b)| {
            Some(
                a.parse::<i32>()
                    .ok()?
                    .saturating_mul(60)
                    .saturating_add(b.parse::<i32>().ok()?),
            )
        })
        .unwrap_or(720);
    let uhr = |n: i32| format!("{:02}:{:02}", n / 60, n % 60);
    if ui
        .add(
            Slider::new(&mut wert, 0..=1439)
                .show_value(false)
                .text("Tageszeit"),
        )
        .changed()
    {
        zeit = uhr(wert)
    }
    ui.horizontal_wrapped(|ui| {
        for h in [8, 10, 12, 14, 16, 18] {
            if ui
                .selectable_label(zeit == uhr(h * 60), format!("{h} h"))
                .clicked()
            {
                zeit = uhr(h * 60)
            }
        }
    });
    if let Some(jahr) = tag.get(..4).and_then(|s| s.parse::<i32>().ok()) {
        ui.horizontal_wrapped(|ui| {
            for (name, md) in [
                ("März", "03-21"),
                ("Juni", "06-21"),
                ("Sept.", "09-21"),
                ("Dez.", "12-21"),
            ] {
                if ui
                    .selectable_label(tag.ends_with(md), name)
                    .on_hover_text(format!("21. {name}"))
                    .clicked()
                {
                    tag = format!("{jahr:04}-{md}")
                }
            }
        });
    }
    if tag.get(5..7) == Some("10") && zeit.starts_with("02:") {
        ui.checkbox(
            &mut s.zweite_stunde,
            crate::sprache::t("Bei Zeitumstellung zweite Stunde"),
        );
    }
    s.zeit = format!("{tag}T{zeit}");
}
impl Bedienung {
    fn standort(&mut self, ui: &mut Ui, m: &Modell, st: &mut Studie) {
        ui.collapsing(crate::sprache::t("Standort und Nordrichtung"), |ui| {
            if let Ok(o) = st.ort(m) {
                ui.label(txt(crate::sprache::satz!(
                    "{:.5}° N · {:.5}° E · Nord {:+.2}°",
                    o.breite,
                    o.laenge,
                    o.nord_grad
                )));
                ui.label(txt(&o.beleg));
            }
            ui.label(txt(
                "Norden im Uhrzeigersinn ab Blatt-oben. UTC in Minuten leer lassen für MEZ/MESZ.",
            ));
            Grid::new("sonnenort").show(ui, |ui| {
                feld(ui, "Breite °", &mut self.lat);
                feld(ui, "Länge °", &mut self.lon);
                feld(ui, "Nord °", &mut self.nord);
                feld(ui, "UTC ± min", &mut self.zone);
            });
            ui.add(
                TextEdit::singleline(&mut self.quelle)
                    .hint_text(crate::sprache::t("Beleg zur Orientierung")),
            );
            if ui.button(crate::sprache::t("Standort verwenden")).clicked() {
                if let (Some(breite), Some(laenge), Some(nord_grad)) =
                    (self.lat, self.lon, self.nord)
                {
                    if self.zone.is_some_and(|x| x.fract() != 0.) {
                        self.fehler = true;
                        self.meldung = "UTC in ganzen Minuten angeben.".into();
                        return;
                    }
                    st.manuell = Some(Ort {
                        breite,
                        laenge,
                        nord_grad,
                        utc_minuten: self.zone.map(|x| x as i32),
                        beleg: self.quelle.clone(),
                    });
                    st.umgebung = false;
                    st.horizont = false;
                    self.meldung.clear();
                } else {
                    self.meldung = "Koordinaten und Nordrichtung ergänzen.".into();
                    self.fehler = true;
                }
            }
            if st.manuell.is_some()
                && ui
                    .button(crate::sprache::t("Zur Kartenlage zurück"))
                    .clicked()
            {
                st.manuell = None;
                st.umgebung = true;
                st.horizont = true;
            }
        });
    }
    fn nachbarn(&mut self, ui: &mut Ui, b: &Blatt, st: &mut Studie) {
        let u = &b.befund().umfeld;
        ui.collapsing(crate::sprache::satz!("Nachbargebäude · {} von {}",u.anzahl(),u.bauten.len()),|ui|{
            ui.label(txt(format!("{} · {}",u.aufnahme,u.bezug)));
            ui.label(txt("Dächer nach Oberflächenraster. Die ausgeschlossenen eigenen Umrisse bleiben im Aufmaß."));
            for s in &u.protokoll{ui.label(txt(s).color(WARNUNG));}
            ScrollArea::vertical().id_salt("nachbarn").max_height(144.).show(ui,|ui|{
                for g in &u.bauten{
                    let text=format!("{:.0} m · {}",g.abstand_m,g.id);
                    if ui.selectable_label(self.nachbar==g.id,txt(text).color(if g.modelliert{TEAL}else{WARNUNG})).on_hover_text(&g.status).clicked(){
                        self.nachbar=g.id.clone();
                        let anpassung=st.korrekturen.iter().find(|k|k.id==g.id);
                        self.grund=anpassung.map_or(String::new(),|k|k.beleg.clone());
                        self.dach=anpassung.and_then(|k|k.dach_z);
                    }
                }
            });
            if let Some(g)=u.bauten.iter().find(|g|self.nachbar==g.id){
                ui.label(txt(format!("{} · {}",g.id,g.status)));
                if let Some([a,b])=g.modell_z_spannweite{ui.label(txt(crate::sprache::satz!("Dach Z {a:+.2} bis {b:+.2} m")));}
                if let Some([a,b,c])=g.ueber_grund_m{
                    ui.label(txt(crate::sprache::satz!("Über Grund · P10 {a:.1} · Median {b:.1} · P90 {c:.1} m")));
                }
                ui.label(txt(crate::sprache::satz!("{} Rasterzellen · {:.0} % Abdeckung",g.zellen,100.*g.abdeckung)));
                Grid::new(("neben",&g.id)).show(ui,|ui|feld(ui,"Dach Z im Modell",&mut self.dach));
                ui.add(TextEdit::singleline(&mut self.grund).hint_text(crate::sprache::t("Beleg für Höhe oder Ausschluss")));
                let aktiv=!self.grund.trim().is_empty();
                let (an,aus)=ui.horizontal_wrapped(|ui|(ui.add_enabled(aktiv && self.dach.is_some(),Button::new(crate::sprache::t("Dach ersetzen"))).clicked(),ui.add_enabled(aktiv,Button::new(crate::sprache::t("Ausschließen"))).clicked())).inner;
                if an||aus{
                    st.korrekturen.retain(|k|k.id!=self.nachbar);
                    st.korrekturen.push(Korrektur{id:self.nachbar.clone(),ausblenden:aus,dach_z:if aus{None}else{self.dach},beleg:self.grund.clone()});
                }
            }
            let mut weg=None;
            for k in &st.korrekturen{
                if ui.small_button(crate::sprache::satz!("{} · Zurücksetzen",k.id)).clicked(){weg=Some(k.id.clone());}
            }
            if let Some(id)=weg{st.korrekturen.retain(|k|k.id!=id);}
        });
    }

    pub fn zeigen(&mut self, ui: &mut Ui, m: &mut Modell, b: &mut Blatt, edit: bool) {
        if self.id != m.id {
            *self = Self::default();
            self.id = m.id.clone();
        }
        let mut st = b.studie(m);
        if self.quelle.is_empty() && self.lon.is_none() {
            if let Some(o) = &st.manuell {
                self.lon = Some(o.laenge);
                self.lat = Some(o.breite);
                self.nord = Some(o.nord_grad);
                self.zone = o.utc_minuten.map(f64::from);
                self.quelle = o.beleg.clone();
            }
        }
        let vorher = st.clone();
        gruppe(ui, "SONNE UND SCHATTEN");
        datum(ui, &mut st);
        let stand = st.stand(m);
        match &stand {
            Ok(z) => {
                ui.label(
                    txt(crate::sprache::satz!(
                        "{} · Azimut {:.1}° · Höhe {:.1}°",
                        z.zone(),
                        z.azimut_grad,
                        z.hoehe_grad
                    ))
                    .color(TEAL),
                );
                let winkel = z
                    .fernhorizont_grad
                    .filter(|_| z.ferne_aktiv)
                    .map_or_else(String::new, |v| format!(" · {v:.1}°"));
                ui.label(txt(format!("{}{winkel}", z.status())));
            }
            Err(e) => {
                ui.label(txt(e).color(WARNUNG));
            }
        }
        ui.add_enabled_ui(st.manuell.is_none(), |ui| {
            ui.checkbox(&mut st.umgebung, crate::sprache::t("Gelände und Nachbarn"));
            ui.checkbox(&mut st.horizont, crate::sprache::t("Berghorizont · PVGIS"));
        });
        let anzahl = m
            .schutzteile()
            .filter(|(_, d, _)| !d.verdeckt)
            .map(|(_, d, _)| 1 + d.versatz.len())
            .sum::<usize>();
        if anzahl > 0 {
            ui.checkbox(&mut st.aufnahmezustand, crate::sprache::t("Sonnenschutz wie im Modell"))
                .on_hover_text(crate::sprache::t("Ausgeschaltet werden nur als beweglich belegte Teile ausgeblendet. Feste Bauteile bleiben in der Berechnung."));
            let zustand = if st.aufnahmezustand {
                "mitgerechnet"
            } else {
                "ausgeblendet"
            };
            ui.collapsing(
                crate::sprache::satz!("{anzahl} bewegliche Teile {zustand}"),
                |ui| {
                    for (i, d, z) in m.schutzteile().filter(|(_, d, _)| !d.verdeckt) {
                        ui.label(bold(
                            format!("{} · {} × {}", d.name, 1 + d.versatz.len(), z.art),
                            12.,
                        ));
                        ui.label(txt(crate::sprache::satz!("Detail {i} · {}", z.beleg)));
                    }
                },
            );
        }
        if m.waende.iter().any(|w| w.dicke.is_none()) {
            ui.checkbox(&mut st.ohne_wandannahmen, crate::sprache::t("Ohne angenommene Wanddicken"))
                .on_hover_text(crate::sprache::t("In der Gegenprobe wirft eine Wand ohne Dickenmaß als Fläche auf der Achse Schatten. Die Brüstung bleibt erhalten. Eingetragene Wandmaße, Geländer und Balkonplatten bleiben wirksam."));
        }
        if vorher == st && stand.is_ok() {
            auswahl(ui, m, b);
        }
        if st.umgebung {
            let mut frei = b.freistellen();
            if ui
                .checkbox(
                    &mut frei,
                    crate::sprache::t("Nachbarn nur als Schatten zeigen"),
                )
                .changed()
            {
                b.schatten(frei)
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button(crate::sprache::t("Umfeld einpassen")).clicked() {
                    b.schatten(false);
                    b.umfeld_einpassen();
                }
                if ui.button(crate::sprache::t("Haus im Fokus")).clicked() {
                    b.schatten(false);
                    b.fit();
                    b.zoom = 0.82;
                }
            });
            ui.checkbox(&mut st.restflaechen,crate::sprache::t("Weitere Oberflächen im Nahbereich")).on_hover_text(crate::sprache::t("Empfindlichkeitsvergleich mit den nicht klassifizierten Erhebungen des historischen DOM außerhalb der Gebäude."));
        }
        self.standort(ui, m, &mut st);
        if st.umgebung {
            self.nachbarn(ui, b, &mut st);
        }
        let mut reset = false;
        let ok = st.stand(m).is_ok() && !b.befund().fehler && st == vorher;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    ok && edit && m.sonne.as_ref() != Some(&st),
                    Button::new(crate::sprache::t("Im Projekt merken")),
                )
                .on_hover_text(crate::sprache::t(
                    "Zeit, Standort und Ausnahmen übernehmen. Dann das Aufmaß speichern.",
                ))
                .clicked()
            {
                m.sonne = Some(st.clone());
                self.fehler = false;
                self.meldung = "Im Aufmaß übernommen. Speichern sichert den Stand.".into();
                reset = true;
            }
            if ui
                .button(crate::sprache::t("Zurücksetzen"))
                .on_hover_text(crate::sprache::t(
                    "Wie im Projekt oder Ausgangszeit der Studie",
                ))
                .clicked()
            {
                reset = true;
                self.meldung.clear();
            }
            if ui
                .add_enabled(ok, Button::new(crate::sprache::t("Tagesbericht …")))
                .on_hover_text(crate::sprache::t(
                    "Einzelner Zeitpunkt und stündliche Werte als JSON",
                ))
                .clicked()
            {
                if let Some(p) = rfd::FileDialog::new()
                    .set_title(crate::sprache::t("Schattenstudie · neue Datei"))
                    .set_file_name("Schatten.json")
                    .add_filter(crate::sprache::t("Tagesbericht"), &["json"])
                    .save_file()
                {
                    match crate::atelier::raum::ausgabe::sonnenbericht(m, &st, &p, true) {
                        Ok(()) => {
                            self.fehler = false;
                            self.meldung = format!("Gespeichert · {}", p.display());
                        }
                        Err(e) => {
                            self.fehler = true;
                            self.meldung = e;
                        }
                    }
                }
            }
        });
        if reset {
            b.zeit_setzen(None)
        } else if vorher != st {
            b.zeit_setzen(Some(st));
            self.meldung.clear();
        }
        if !self.meldung.is_empty() {
            ui.label(txt(&self.meldung).color(if self.fehler { RED } else { TEAL }));
        }
        ui.label(txt("Studie bei klarem Himmel. Bruttoöffnung ohne Abzug der Rahmen. Modellmaße und Datenstand prüfen."));
        let offen = m.sichtauftraege();
        if offen>0 && ui.link(crate::sprache::satz!("Nachaufnahme an {offen} Wänden")).on_hover_text(crate::sprache::t("Mögliche weitere Öffnungen fehlen in der Berechnung. Prüfstellen auf den betroffenen Wänden ansehen.")).clicked(){
            b.prueffarben_setzen(true);
            return;
        }
        if let Some(v) = &b.befund().ergebnis {
            let mut wahl = None;
            let name = b
                .objekt(m)
                .and_then(|w| b.loch.and_then(|j| w.oeffnungen.get(j)))
                .map(|o| o.id.as_str());
            let geprueft = v.fenster.iter().filter(|x| x.direkt.is_some()).count();
            let hell = v
                .fenster
                .iter()
                .filter(|x| x.direkt.is_some_and(|n| n > 0))
                .count();
            ui.collapsing(
                crate::sprache::satz!("Öffnungen · {hell} von {geprueft} mit Sonne"),
                |ui| {
                    ui.add(
                        TextEdit::singleline(&mut self.filter)
                            .hint_text(crate::sprache::t("Kennung, Ebene, Status")),
                    );
                    ui.label(txt(crate::sprache::satz!(
                        "{} offen · Prozent direkt besonnt",
                        v.fenster.len() - geprueft
                    )));
                    let q = self.filter.trim().to_lowercase();
                    ScrollArea::vertical()
                        .id_salt("sonnenfelder")
                        .max_height(240.)
                        .show(ui, |ui| {
                            for f in &v.fenster {
                                if !q.is_empty()
                                    && !format!(
                                        "{} {} {} {} {} {}",
                                        f.kennung, f.wand, f.ebene, f.teil, f.status, f.beleg
                                    )
                                    .to_lowercase()
                                    .contains(&q)
                                {
                                    continue;
                                }
                                let wert = f.direkt.map_or_else(
                                    || "offen".into(),
                                    |d| {
                                        format!(
                                            "{:.0} %",
                                            100. * d as f64 / v.punkte_pro_oeffnung as f64
                                        )
                                    },
                                );
                                if ui
                                    .selectable_label(
                                        Some(f.kennung.as_str()) == name,
                                        format!("{} · {} · {wert}", f.kennung, f.status),
                                    )
                                    .on_hover_text(&f.beleg)
                                    .clicked()
                                {
                                    wahl = Some(f.kennung.clone());
                                }
                            }
                        });
                },
            );
            if let Some(kennung) = wahl {
                if let Some((i, j)) = m.waende.iter().enumerate().find_map(|(i, w)| {
                    w.oeffnungen
                        .iter()
                        .position(|o| o.id == kennung)
                        .map(|j| (i, j))
                }) {
                    b.wahl(Some(i), Some(j));
                    b.ebene = m.waende[i].ebene;
                }
            }
        }
        ui.separator();
    }
}
