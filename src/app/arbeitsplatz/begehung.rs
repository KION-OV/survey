//! Gemeinsame Ortskarte und zeitbezogene Belege einer Begehung.
//! Die Karte zeichnet vorhandene Wandachsen, Treppen und verknüpfte Stellen.
use super::*;
use crate::atelier::{
    begehung::{anker, Begehung, Quelle},
    bildbezug, kamerabild, Punkt,
};

#[derive(Default)]
pub(super) struct Ansicht {
    lauf: usize,
    index: usize,
    zuordnung: String,
    treppen: Vec<usize>,
    notiz: String,
    bearbeiten: bool,
    fehler: String,
    modus: usize,
    raum: bool,
    vorschau: crate::atelier::raum::begehung::Ansicht,
}
enum Aktion {
    Zu,
    Bauteil(usize, Option<usize>),
    Treppe(usize),
    Film(usize, f64, f64),
    Bild(usize),
    Aendern(bool),
    Zurueck,
    Frage(String),
}

// Nur lokale, durch die Originaldatei belegte Zeitpunkte anbieten. Eine
// nachträglich hinzugefügte Bildfolge desselben Films erweitert den Befund nicht.
fn bild_zu_zeit(
    q: &Quelle,
    alle: &[bildbezug::Aufnahme],
    a: f64,
    b: f64,
    ziel: f64,
) -> Option<(usize, f64)> {
    q.bilder
        .iter()
        .filter_map(|&n| {
            let t = alle
                .get(n.checked_sub(1)?)?
                .zeit
                .as_ref()?
                .strip_suffix(" s")?
                .parse::<f64>()
                .ok()?;
            (t >= a - 0.5 && t <= b + 0.5).then_some((n, t))
        })
        .min_by(|(_, x), (_, y)| (x - ziel).abs().total_cmp(&(y - ziel).abs()))
}

impl Ansicht {
    fn wechseln(&mut self, n: usize) {
        self.index = n;
        self.notiz.clear();
        self.zuordnung.clear();
        self.treppen.clear();
        self.bearbeiten = false;
        self.fehler.clear();
        self.modus = 0;
        self.vorschau = Default::default();
    }
    fn karte(&mut self, ui: &mut Ui, m: &Modell, b: &Begehung, stand: &str, h: f32) {
        let (r, mouse) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
        let p = ui.painter_at(r);
        p.rect_filled(r, 8., PAPER);
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        let laeufe = m.treppen.iter().map(|t| t.stufen()).collect::<Vec<_>>();
        for a in m
            .waende
            .iter()
            .flat_map(|w| [w.a, w.b])
            .chain(laeufe.iter().flatten().flatten().copied())
        {
            for i in 0..2 {
                min[i] = min[i].min(a[i]);
                max[i] = max[i].max(a[i]);
            }
        }
        let mitte: Punkt = std::array::from_fn(|i| (min[i] + max[i]) * 0.5);
        let skala = ((r.width() - 84.) / (max[0] - min[0]).max(0.01) as f32)
            .min((r.height() - 94.) / (max[1] - min[1]).max(0.01) as f32);
        let lage = |q: Punkt| {
            r.center() + vec2((q[0] - mitte[0]) as f32, (q[1] - mitte[1]) as f32) * skala
        };
        p.text(
            r.min + vec2(13., 12.),
            Align2::LEFT_TOP,
            if laeufe.is_empty() {
                crate::sprache::t("Wandachsen aller Geschosse")
            } else {
                crate::sprache::t("Wände und gezeichnete Treppen")
            },
            FontId::proportional(13.),
            SUB,
        );
        for w in &m.waende {
            p.line_segment(
                [lage(w.a), lage(w.b)],
                (1.7, Color32::from_rgb(146, 164, 183)),
            );
        }
        let stair = Color32::from_rgb(157, 84, 12);
        let mut mitten = Vec::new();
        for (i, t) in laeufe.iter().enumerate() {
            let markiert = b.ergebnis.stiegen.get(self.index).is_some()
                && b.bezug(self.index).0 == stand
                && b.modelltreppen(self.index).contains(&(i + 1));
            let (anfang, ende) = crate::atelier::rahmen(t.iter().flatten());
            let ort = Rect::from_two_pos(lage(anfang), lage(ende));
            mitten.push(ort.center());
            if markiert {
                p.rect_filled(ort.expand(3.), 3., Color32::from_rgb(253, 223, 174));
            }
            for stufe in t {
                p.add(Shape::closed_line(
                    stufe.iter().copied().map(lage).collect(),
                    Stroke::new(if markiert { 1.35_f32 } else { 0.95_f32 }, stair),
                ));
            }
        }
        let mut label = Vec::<Pos2>::new();
        let index = self.index;
        let mut aktiv = 0;
        for i in (0..b.ergebnis.stiegen.len())
            .filter(|&i| i != index)
            .chain((index < b.ergebnis.stiegen.len()).then_some(index))
        {
            let (snapshot, ids) = b.bezug(i);
            if snapshot != stand || b.wahl(i).is_some_and(|z| z.verworfen) {
                continue;
            }
            let mut bezug = b
                .modelltreppen(i)
                .first()
                .and_then(|n| mitten.get(n.checked_sub(1)?))
                .copied();
            let farbe = if i == self.index {
                TEAL
            } else {
                Color32::from_rgb(101, 86, 173)
            };
            for id in ids {
                if let Some(q) = anker(m, id) {
                    let w = &m.waende[q.wand];
                    let punkt = lage(q.mitte);
                    bezug.get_or_insert(punkt);
                    let [a, e] = if let Some(j) = q.loch {
                        let o = &w.oeffnungen[j];
                        [w.punkt(o.ab), w.punkt(o.ab + o.breite)]
                    } else {
                        [w.a, w.b]
                    };
                    p.line_segment([lage(a), lage(e)], (4., farbe));
                    p.circle_filled(punkt, 5., farbe);
                    p.circle_stroke(punkt, 6., (1.4, WHITE));
                }
            }
            if let Some(pt) = bezug {
                aktiv += 1;
                let mut ort = pt - vec2(0., 25.);
                for winkel in [0_f32, 0.78, -0.78, 1.57, -1.57, 2.4, -2.4, 3.14] {
                    let neu = pt + vec2(winkel.sin(), -winkel.cos()) * 29.;
                    if r.shrink(16.).contains(neu) && label.iter().all(|l| l.distance(neu) > 30.) {
                        ort = neu;
                        break;
                    }
                }
                label.push(ort);
                p.line_segment([pt, ort], (1.6, farbe));
                p.circle_filled(ort, 14., farbe);
                p.circle_stroke(ort, 14., (1., WHITE));
                p.text(
                    ort,
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    FontId::proportional(15.),
                    WHITE,
                );
                if mouse.clicked()
                    && mouse
                        .interact_pointer_pos()
                        .is_some_and(|v| ort.distance(v) < 17.)
                {
                    self.wechseln(i);
                }
            }
        }
        if aktiv == 0 {
            p.text(
                r.left_bottom() + vec2(12., -12.),
                Align2::LEFT_BOTTOM,
                crate::sprache::t("Keine aktuelle Zuordnung"),
                FontId::proportional(13.),
                WARNUNG,
            );
        }
    }

    fn filmspur(ui: &mut Ui, q: &Quelle, belege: &[bildbezug::Aufnahme], op: &mut Option<Aktion>) {
        if q.weg == "foto" {
            return;
        }
        let (r, maus) = ui.allocate_exact_size(vec2(ui.available_width(), 78.), Sense::click());
        let p = ui.painter_at(r);
        p.rect_filled(r, 7., PAPER);
        let x0 = r.left() + 12.;
        let dx = (r.width() - 24.).max(1.);
        let y = r.top();
        let x = |t: f64| x0 + dx * ((t - q.von) / (q.bis - q.von)).clamp(0., 1.) as f32;
        let s = |t: f64| format!("{t:.1} s").replace('.', crate::sprache::dezimal());
        let titel = if !q.tonspur {
            "Bildzeiten · keine Tonspur"
        } else if q.ton.is_empty() {
            "Bildzeiten · Ton aus"
        } else {
            "Bildzeiten und Ton"
        };
        p.text(
            pos2(x0, y + 7.),
            Align2::LEFT_TOP,
            titel,
            FontId::proportional(13.),
            INK,
        );
        for &t in &q.bildzeiten {
            p.line_segment([pos2(x(t), y + 27.), pos2(x(t), y + 41.)], (2., TEAL));
        }
        let balken = |a: f64, b: f64| Rect::from_min_max(pos2(x(a), y + 45.), pos2(x(b), y + 52.));
        p.rect_filled(balken(q.von, q.bis), 2., EDGE);
        for &[a, b] in &q.ton {
            p.rect_filled(balken(a, b), 2., Color32::from_rgb(103, 87, 166));
        }
        let label = FontId::proportional(12.);
        p.text(
            pos2(x0, y + 57.),
            Align2::LEFT_TOP,
            s(q.von),
            label.clone(),
            SUB,
        );
        p.text(
            pos2(x0 + dx, y + 57.),
            Align2::RIGHT_TOP,
            s(q.bis),
            label,
            SUB,
        );
        if let Some(pos) = maus
            .hover_pos()
            .filter(|v| v.y >= y + 21. && v.y <= y + 56.)
        {
            let t = q.von + ((pos.x - x0) / dx).clamp(0., 1.) as f64 * (q.bis - q.von);
            p.line_segment([pos2(x(t), y + 23.), pos2(x(t), y + 54.)], (1., INK));
            let punkt = bild_zu_zeit(q, belege, q.von, q.bis, t)
                .filter(|&(_, u)| pos.y < y + 43. && (x(u) - pos.x).abs() <= 7.);
            let klick = maus.clicked();
            if let Some((n, u)) = punkt {
                maus.on_hover_text(crate::sprache::satz!("Einzelbild #{n} · {} öffnen", s(u)));
                if klick {
                    *op = Some(Aktion::Bild(n));
                }
            } else {
                maus.on_hover_text(crate::sprache::satz!("Original bei {} abspielen", s(t)));
                if klick {
                    *op = Some(Aktion::Film(q.nr - 1, t, (t + 5.).min(q.bis)));
                }
            }
        }
    }

    fn sprachhinweise(ui: &mut Ui, b: &Begehung, op: &mut Option<Aktion>) {
        let n = b
            .ergebnis
            .stellen
            .iter()
            .filter(|s| s.art == "Sprache")
            .count();
        if n == 0 {
            return;
        }
        ui.add_space(6.);
        ui.label(bold("Gesprochene Hinweise", 15.));
        for (i, s) in b
            .ergebnis
            .stellen
            .iter()
            .enumerate()
            .filter(|(_, s)| s.art == "Sprache")
        {
            if let (Some(a), Some(bis)) = (s.von, s.bis) {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .small_button(crate::sprache::satz!("{} · Abspielen", s.zeit()))
                        .on_hover_text(&b.quellen[s.medium - 1].name)
                        .clicked()
                    {
                        *op = Some(Aktion::Film(s.medium - 1, a, bis));
                    }
                    ui.label(txt(crate::sprache::satz!("Beleg {}", i + 1)).color(SUB));
                });
                ui.label(&s.text);
            }
        }
        ui.add_space(6.);
    }

    fn zeiten(
        &mut self,
        ui: &mut Ui,
        b: &Begehung,
        belege: &[bildbezug::Aufnahme],
        op: &mut Option<Aktion>,
    ) {
        let e = &b.ergebnis;
        let auswahl = e.stiegen.get(self.index);
        ui.horizontal_wrapped(|ui| {
            if auswahl.is_some() {
                ui.selectable_value(&mut self.modus, 0, crate::sprache::t("Zur Auswahl"));
            }
            ui.selectable_value(&mut self.modus, 1, crate::sprache::t("Alle Belege"));
            if b.mit_ton {
                ui.selectable_value(&mut self.modus, 2, crate::sprache::t("Sprache"));
            }
        });
        let mut n = 0;
        for (i, s) in e.stellen.iter().enumerate() {
            if self.modus == 0 && auswahl.is_some_and(|v| !v.stellen.contains(&(i + 1)))
                || self.modus == 2 && s.art != "Sprache"
            {
                continue;
            }
            let Some(q) = b.quellen.get(s.medium.saturating_sub(1)) else {
                continue;
            };
            n += 1;
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    bold(format!("{} · {} · {}", i + 1, s.art, s.zeit()), 13.)
                        .color(if s.art == "Sprache" { TEAL } else { INK }),
                )
                .on_hover_text(&q.name);
                if let (Some(a), Some(bis)) = (s.von, s.bis) {
                    if ui
                        .small_button(crate::sprache::t("Abspielen"))
                        .on_hover_text(crate::sprache::satz!(
                            "{} · {:.1} bis {:.1} s · lokal mit ffplay öffnen",
                            q.name,
                            a,
                            bis
                        ))
                        .clicked()
                    {
                        *op = Some(Aktion::Film(s.medium - 1, a, bis));
                    }
                    if s.art == "Bild" {
                        if let Some((n, t)) = bild_zu_zeit(q, belege, a, bis, (a + bis) * 0.5) {
                            if ui
                                .small_button(crate::sprache::satz!("Einzelbild #{n}"))
                                .on_hover_text(crate::sprache::satz!("Lokales Original · {t:.3} s"))
                                .clicked()
                            {
                                *op = Some(Aktion::Bild(n));
                            }
                        }
                    }
                } else if let Some(k) = q.bilder.first() {
                    if ui
                        .small_button(crate::sprache::satz!("Original #{k}"))
                        .clicked()
                    {
                        *op = Some(Aktion::Bild(*k));
                    }
                }
            });
            ui.label(&s.text);
        }
        if n == 0 {
            ui.label(txt(if self.modus == 2 {
                crate::sprache::t("Keine verwertbare Sprachaussage für diesen Auftrag.")
            } else {
                crate::sprache::t("Keine passenden Belege.")
            }));
        }
    }

    fn quellen(ui: &mut Ui, quellen: &[Quelle]) {
        for q in quellen {
            ui.label(bold(format!("{} · {}", q.nr, q.name), 13.));
            ui.label(txt(q.kurz()));
            if q.weg != "foto" {
                let listen = |v: &[f64]| {
                    v.iter()
                        .map(|s| format!("{s:.2}"))
                        .collect::<Vec<_>>()
                        .join(" · ")
                };
                if !q.bildzeiten.is_empty() {
                    ui.label(txt(crate::sprache::satz!(
                        "Bildzeiten in Sekunden · {}",
                        listen(&q.bildzeiten)
                    )));
                }
                if !q.ton.is_empty() {
                    ui.label(txt(crate::sprache::satz!(
                        "Ton in Sekunden · {}",
                        q.ton
                            .iter()
                            .map(|[a, b]| format!("{a:.2}–{b:.2}"))
                            .collect::<Vec<_>>()
                            .join(" · ")
                    )));
                }
                for [a, b] in q.tonluecken() {
                    ui.label(
                        txt(crate::sprache::satz!("Ton fehlt · {a:.2}–{b:.2} s")
                            .replace('.', crate::sprache::dezimal()))
                        .color(WARNUNG),
                    );
                }
                if !q.lokalzeiten.is_empty() {
                    ui.label(txt(crate::sprache::satz!(
                        "Lokale Zuordnung · {} Zeitmarken zu {} Einzelbildern",
                        q.lokalzeiten.len(),
                        q.bilder.len()
                    )));
                }
                if !q.details.is_empty() {
                    ui.label(txt(crate::sprache::satz!(
                        "{} Abrufe über das Videowerkzeug",
                        q.details.len()
                    )));
                }
            }
            ui.label(txt(format!("SHA256 · {}", q.sha)).color(SUB));
        }
    }

    fn befund(
        &mut self,
        ui: &mut Ui,
        m: &Modell,
        b: &Begehung,
        stand: &str,
        edit: bool,
        op: &mut Option<Aktion>,
    ) {
        let Some(s) = b.ergebnis.stiegen.get(self.index) else {
            ui.label(bold("Lage noch offen", 18.));
            ui.label(txt("Der KI-Agent konnte kein Stiegenhaus verorten."));
            return;
        };
        let (alt, ids) = b.bezug(self.index);
        let notiz = b.wahl(self.index);
        ui.label(bold(format!("{} · {}", self.index + 1, s.name), 19.).color(TEAL));
        ui.label(&s.ort);
        if alt != stand {
            ui.label(txt("Modell geändert. Alte Bezüge bleiben im Protokoll und werden erst nach deiner Zuordnung wieder auf der Karte angezeigt.").color(WARNUNG));
        }
        if let Some(z) = notiz {
            ui.label(bold(
                if z.verworfen {
                    crate::sprache::t("Verworfen")
                } else {
                    crate::sprache::t("Eigene Zuordnung")
                },
                13.,
            ));
            ui.label(&z.notiz);
        }
        let treppen = b.modelltreppen(self.index);
        if !treppen.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for &nr in treppen {
                    if alt == stand {
                        if let Some(t) = m.treppen.get(nr - 1) {
                            if ui
                                .button(crate::sprache::satz!(
                                    "Treppe {} · {} → {}",
                                    nr,
                                    m.ebenen[t.ebene].name,
                                    m.ebenen[t.ebene + 1].name
                                ))
                                .on_hover_text(crate::sprache::satz!(
                                    "{} Steigungen · Modellbreite {:.2} {} · {}",
                                    t.steigungen,
                                    t.breite,
                                    m.einheit,
                                    t.quelle
                                ))
                                .clicked()
                            {
                                *op = Some(Aktion::Treppe(nr - 1));
                            }
                        }
                    } else {
                        ui.label(
                            txt(crate::sprache::satz!("Treppe {nr} · früherer Stand")).color(SUB),
                        );
                    }
                }
            });
        }
        if ids.is_empty() {
            if treppen.is_empty() && !notiz.is_some_and(|z| z.verworfen) {
                ui.label(txt("Zuordnung zu einem Bauteil offen.").color(WARNUNG));
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                for id in ids {
                    if let Some(q) = anker(m, id).filter(|_| alt == stand) {
                        let w = &m.waende[q.wand];
                        if ui
                            .button(id)
                            .on_hover_text(crate::sprache::satz!(
                                "{} · Wand {} · X {:.2} · Y {:.2} {} · im Modell auswählen",
                                m.ebenen[w.ebene].name,
                                w.id,
                                q.mitte[0],
                                q.mitte[1],
                                m.einheit
                            ))
                            .clicked()
                        {
                            *op = Some(Aktion::Bauteil(q.wand, q.loch));
                        }
                    } else {
                        ui.label(txt(id).color(SUB));
                    }
                }
            });
        }
        ui.label(bold("Was dafür spricht", 14.));
        ui.label(&s.indizien);
        ui.label(bold("Andere Erklärung", 14.));
        ui.label(&s.alternative);
        ui.label(bold("Gezielt nachsehen", 14.));
        ui.label(&s.nachaufnahme);
        ui.horizontal_wrapped(|ui|{
            if ui.button(crate::sprache::t("Dazu nachfragen")).clicked(){
                *op=Some(Aktion::Frage(format!("Prüfe deine Zuordnung „{}“ anhand der Begehung, der Belege und meiner Korrekturen. ",s.name)));
            }
            if edit&&ui.button(crate::sprache::t("Zuordnung bearbeiten")).clicked(){
                self.bearbeiten=true;
                self.zuordnung=if alt==stand{ids.join(", ")}else{String::new()};
                self.treppen=if alt==stand{treppen.to_vec()}else{vec![]};
                self.notiz.clear();
            }
            if edit&&notiz.is_some() &&ui.button(crate::sprache::t("Letzte Zuordnung zurücknehmen")).clicked(){*op=Some(Aktion::Zurueck);}
        });
        if edit && self.bearbeiten {
            if !m.treppen.is_empty() {
                ui.label(bold("Gezeichnete Treppen zuordnen", 14.));
                ui.horizontal_wrapped(|ui| {
                    for (i, t) in m.treppen.iter().enumerate() {
                        let nr = i + 1;
                        let mut aktiv = self.treppen.contains(&nr);
                        if ui
                            .checkbox(
                                &mut aktiv,
                                format!(
                                    "{} · {} → {}",
                                    nr,
                                    m.ebenen[t.ebene].name,
                                    m.ebenen[t.ebene + 1].name
                                ),
                            )
                            .on_hover_text(&t.quelle)
                            .changed()
                        {
                            if aktiv {
                                self.treppen.push(nr);
                                self.treppen.sort_unstable();
                            } else {
                                self.treppen.retain(|&n| n != nr);
                            }
                        }
                    }
                });
            }
            ui.label(txt(
                "Vorhandene Wand oder Öffnung wählen. Mehrere Kennungen mit Komma trennen.",
            ));
            let mut ziele = m
                .waende
                .iter()
                .flat_map(|w| std::iter::once(&w.id).chain(w.oeffnungen.iter().map(|o| &o.id)))
                .collect::<Vec<_>>();
            ziele.sort();
            ComboBox::from_id_salt("zuordnung-stiege")
                .selected_text(crate::sprache::t("Bauteil hinzufügen"))
                .width(ui.available_width() - 12.)
                .show_ui(ui, |ui| {
                    for id in ziele {
                        if ui.selectable_label(false, id).clicked()
                            && !self.zuordnung.split(',').any(|q| q.trim() == id)
                        {
                            if !self.zuordnung.is_empty() {
                                self.zuordnung.push_str(", ");
                            }
                            self.zuordnung.push_str(id);
                        }
                    }
                });
            ui.add(
                TextEdit::singleline(&mut self.zuordnung)
                    .desired_width(f32::INFINITY)
                    .hint_text(crate::sprache::t("Leer für offene Lage")),
            );
            ui.add(
                TextEdit::multiline(&mut self.notiz)
                    .desired_width(f32::INFINITY)
                    .desired_rows(2)
                    .hint_text(crate::sprache::t("Grund oder Beleg der Korrektur")),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button(crate::sprache::t("Zuordnung sichern")).clicked() {
                    *op = Some(Aktion::Aendern(false));
                }
                if ui
                    .button(crate::sprache::t("Vermutung verwerfen"))
                    .clicked()
                {
                    *op = Some(Aktion::Aendern(true));
                }
                if ui.button(crate::sprache::t("Abbrechen")).clicked() {
                    self.bearbeiten = false;
                }
            });
        } else if !edit {
            ui.label(txt(
                "Vorschau · Für eigene Zuordnungen die Begehung erst übernehmen.",
            ));
        }
        if notiz.is_some() {
            ui.collapsing(
                crate::sprache::t("Ursprünglicher Vorschlag und Änderungen"),
                |ui| {
                    let beschriftung = |a: &[String], t: &[usize]| {
                        a.iter()
                            .cloned()
                            .chain(t.iter().map(|i| format!("Treppe {i}")))
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    ui.label(txt(crate::sprache::satz!(
                        "KI-Agent · {}",
                        beschriftung(&s.anker, &s.treppen)
                    )));
                    for z in b.zuordnung.iter().filter(|z| z.nr == self.index + 1) {
                        ui.label(txt(format!(
                            "{} · {}",
                            beschriftung(&z.anker, &z.treppen),
                            z.notiz
                        )));
                    }
                },
            );
        }
    }

    fn zeigen(&mut self, ui: &mut Ui, m: &Modell, stand: &str, edit: bool) -> Option<Aktion> {
        let mut op = None;
        self.lauf = self.lauf.min(m.begehungen.len().saturating_sub(1));
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Begehung", 19.));
            if ui
                .button(crate::sprache::t("Zum Modell"))
                .on_hover_text("Esc")
                .clicked()
            {
                op = Some(Aktion::Zu);
            }
            if !edit {
                ui.label(bold("Vorschau", 13.).color(WARNUNG));
            }
            if m.begehungen.len() > 1 {
                let alt = self.lauf;
                ComboBox::from_id_salt("begehung-lauf")
                    .selected_text(crate::sprache::satz!(
                        "Durchgang {} / {}",
                        self.lauf + 1,
                        m.begehungen.len()
                    ))
                    .show_ui(ui, |ui| {
                        for (i, q) in m.begehungen.iter().enumerate().rev() {
                            ui.selectable_value(
                                &mut self.lauf,
                                i,
                                format!("{} · {}", i + 1, q.titel()),
                            );
                        }
                    });
                if alt != self.lauf {
                    self.wechseln(0);
                }
            }
        });
        let Some(b) = m.begehungen.get(self.lauf) else {
            return Some(Aktion::Zu);
        };
        if self.index >= b.ergebnis.stiegen.len() {
            self.index = 0;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(b.titel(), 14.).color(TEAL))
                .on_hover_text(crate::ki::anzeigen(&b.lauf));
            if let Some(q) = b.quellen.first() {
                ui.label(
                    txt(if b.quellen.len() == 1 {
                        q.kurz()
                    } else {
                        crate::sprache::satz!("{} Medien", b.quellen.len())
                    })
                    .color(SUB),
                );
            }
        });
        if !self.fehler.is_empty() {
            ui.label(txt(&self.fehler).color(RED));
        }
        ui.separator();
        let h = ui.available_height();
        let belege = bildbezug::bildfolge(&m.quellen);
        let kopf = |ui: &mut Ui, z: &mut Self, op: &mut Option<Aktion>| {
            ui.horizontal_wrapped(|ui| {
                for (i, s) in b.ergebnis.stiegen.iter().enumerate() {
                    if ui
                        .selectable_label(z.index == i, format!("{} · {}", i + 1, s.name))
                        .clicked()
                    {
                        z.wechseln(i);
                    }
                }
            });
            if !m.waende.is_empty() || !m.treppen.is_empty() {
                let markiert = b.ergebnis.stiegen.get(z.index).is_some()
                    && b.bezug(z.index).0 == stand
                    && (!b.bezug(z.index).1.is_empty() || !b.modelltreppen(z.index).is_empty());
                if !markiert {
                    z.raum = false;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut z.raum, false, crate::sprache::t("Lageplan"));
                    ui.add_enabled_ui(markiert, |ui| {
                        ui.selectable_value(&mut z.raum, true, crate::sprache::t("Bezüge in 3D"));
                    })
                    .response
                    .on_disabled_hover_text(crate::sprache::t(
                        "Zuerst ein vorhandenes Bauteil zuordnen.",
                    ));
                });
                if z.raum {
                    use crate::atelier::raum::begehung::Ziel;
                    if let Some(ziel) =
                        z.vorschau
                            .zeigen(ui, m, b, z.index, stand, (h * 0.52).clamp(240., 570.))
                    {
                        *op = Some(match ziel {
                            Ziel::Bauteil(w, j) => Aktion::Bauteil(w, j),
                            Ziel::Treppe(k) => Aktion::Treppe(k),
                        });
                    }
                    ui.label(txt("Die Markierung zeigt vorhandene Bauteile im Entwurf. Die Zuordnung zum Stiegenhaus ist eine Vermutung.").color(SUB));
                } else {
                    z.karte(
                        ui,
                        m,
                        b,
                        stand,
                        if ui.available_width() > 410. {
                            (h * 0.42).clamp(195., 475.)
                        } else {
                            210.
                        },
                    );
                    if m.treppen.is_empty() {
                        ui.label(txt("Die Marker zeigen zugehörige Bauteile. Lage und Form der Stiege im Inneren sind offen.").color(SUB));
                    } else {
                        ui.label(txt("Ocker zeigt gezeichnete Treppen. Die Nummern markieren zugeordnete Bauteile. Maße und Ausführung vor Ort prüfen.").color(SUB));
                    }
                }
            }
            for q in b.quellen.iter().filter(|q| q.weg != "foto") {
                if b.quellen.len() > 1 {
                    ui.label(txt(&q.name).color(SUB));
                }
                Self::filmspur(ui, q, &belege, op);
            }
            Self::sprachhinweise(ui, b, op);
            if m.waende.is_empty() && m.treppen.is_empty() {
                ui.label(
                    txt(
                        "Für die Zuordnung im Grundriss zuerst Wände oder Türen im Modell anlegen.",
                    )
                    .color(SUB),
                );
            }
            ui.add_space(6.);
            ui.label(bold("Befund des Agenten", 15.));
            ui.label(crate::ki::anzeigen(&b.ergebnis.befund));
            for s in &b.ergebnis.offen {
                ui.label(txt(s).color(WARNUNG));
            }
            ui.collapsing(crate::sprache::t("Quellen und Zeitbereiche"), |ui| {
                Self::quellen(ui, &b.quellen)
            });
        };
        let details = |ui: &mut Ui, z: &mut Self, op: &mut Option<Aktion>| {
            z.befund(ui, m, b, stand, edit, op);
            ui.add_space(10.);
            ui.label(bold(
                if b.quellen.iter().all(|q| q.weg == "foto") {
                    crate::sprache::t("Bildbelege")
                } else {
                    crate::sprache::t("Bild und Ton")
                },
                15.,
            ));
            z.zeiten(ui, b, &belege, op);
        };
        if ui.available_width() > 870. {
            ui.spacing_mut().item_spacing.x = 18.;
            ui.columns(2, |spalten| {
                ScrollArea::vertical()
                    .id_salt(("rundgang-karte", self.lauf))
                    .show(&mut spalten[0], |ui| {
                        ui.spacing_mut().item_spacing.x = 7.;
                        ui.set_width(ui.available_width());
                        kopf(ui, self, &mut op);
                    });
                ScrollArea::vertical()
                    .id_salt(("rundgang-befund", self.lauf, self.index))
                    .show(&mut spalten[1], |ui| {
                        ui.spacing_mut().item_spacing.x = 7.;
                        ui.set_width(ui.available_width());
                        details(ui, self, &mut op);
                    });
            });
        } else {
            ScrollArea::vertical()
                .id_salt(("rundgang-schmal", self.lauf))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    kopf(ui, self, &mut op);
                    ui.separator();
                    details(ui, self, &mut op);
                });
        }
        op
    }
}
impl App {
    pub(crate) fn begehung_zeigen(&mut self) {
        if let Some(lauf) = self.sichtbar().begehungen.len().checked_sub(1) {
            let mut index = 0;
            if let Some((gespeichert, stelle)) = &self.platz.letzte_stiege {
                if gespeichert == &self.sichtbar().begehungen[lauf].lauf {
                    index = *stelle;
                }
            }
            self.stiege_zeigen(lauf, index);
        }
    }

    pub(crate) fn begehung_starten(&mut self, raum: bool) {
        self.begehung_zeigen();
        if let Some(z) = self.platz.rundgang.as_mut() {
            z.raum = raum;
        }
    }

    pub(super) fn stiege_zeigen(&mut self, lauf: usize, index: usize) {
        if let Some(b) = self.sichtbar().begehungen.get(lauf) {
            self.platz.letzte_stiege = Some((b.lauf.clone(), index));
            self.platz.neben = None;
            self.platz.rundgang = Some(Ansicht {
                lauf,
                index,
                ..Default::default()
            });
            self.ansicht.liste = false;
            self.weg(Seite::Modell);
        }
    }

    pub(super) fn begehung_flaeche(&mut self, c: &Context) -> bool {
        let Some(mut z) = self.platz.rundgang.take() else {
            return false;
        };
        let edit =
            self.stand.modell.is_some() && self.platz.agent.vorschau(self.modell()).is_none();
        let m = self.sichtbar();
        if m.begehungen.is_empty() {
            return false;
        }
        let stand = kamerabild::stand(m);
        let op = CentralPanel::default()
            .frame(Frame::new().fill(WHITE).inner_margin(12))
            .show(c, |ui| z.zeigen(ui, m, &stand, edit))
            .inner;
        let b = &m.begehungen[z.lauf];
        let gemerkt = Some((b.lauf.clone(), z.index));
        match op {
            Some(Aktion::Zu) => {
                self.platz.letzte_stiege = gemerkt;
                return true;
            }
            Some(Aktion::Treppe(k)) => {
                let ebene = m.treppen[k].ebene;
                self.platz.belege.zu(&mut self.platz.blatt);
                self.platz.karte_schliessen();
                self.platz.blatt.ansicht(Sicht::Grundriss);
                self.platz.blatt.ebene(ebene);
                self.platz.blatt.wahl(None, None);
                self.platz.letzte_stiege = gemerkt;
                self.platz.panel = Panel::Eigenschaften;
                self.platz.zeige_treppe = Some(k);
                self.platz.lokal = false;
                self.melden(
                    crate::sprache::satz!(
                        "Treppe {} · Im Ausgangsgeschoss unter „Treppen nach oben“ prüfen.",
                        k + 1
                    ),
                    false,
                );
                return true;
            }
            Some(Aktion::Bauteil(w, j)) => {
                let ebene = m.waende[w].ebene;
                self.platz.belege.zu(&mut self.platz.blatt);
                self.platz.karte_schliessen();
                self.platz.blatt.ansicht(Sicht::Grundriss);
                self.platz.blatt.ebene(ebene);
                self.platz.blatt.wahl(Some(w), j);
                self.platz.letzte_stiege = gemerkt;
                self.platz.panel = Panel::Agent;
                self.platz.lokal = false;
                return true;
            }
            Some(Aktion::Film(q, a, bis)) => {
                z.fehler = self
                    .platz
                    .belege
                    .film(&b.quellen[q], self.dateiname.as_deref(), a, bis)
                    .err()
                    .unwrap_or_default();
            }
            Some(Aktion::Bild(n)) => {
                let m = m.clone();
                self.platz.karte_schliessen();
                self.platz.belege.start(&mut self.platz.blatt, &m, n, false);
                self.platz.letzte_stiege = gemerkt;
                self.platz.panel = Panel::Agent;
                self.platz.lokal = false;
                return true;
            }
            Some(Aktion::Frage(t)) => {
                let lauf = b.lauf.clone();
                self.platz.agent.zur_begehung(lauf, t);
                self.platz.letzte_stiege = gemerkt;
                self.platz.lokal = false;
                self.platz.panel = Panel::Agent;
                return true;
            }
            Some(Aktion::Aendern(_) | Aktion::Zurueck) if edit => {
                let neu = if let Some(Aktion::Aendern(weg)) = op {
                    let ids = if weg {
                        vec![]
                    } else {
                        z.zuordnung
                            .split(',')
                            .map(str::trim)
                            .filter(|v| !v.is_empty())
                            .map(str::to_owned)
                            .collect()
                    };
                    m.stiege_zuordnen(
                        &b.lauf,
                        z.index + 1,
                        ids,
                        if weg { vec![] } else { z.treppen.clone() },
                        &z.notiz,
                        weg,
                    )
                } else {
                    let mut neu = m.clone();
                    let liste = &mut neu.begehungen[z.lauf].zuordnung;
                    if let Some(n) = liste.iter().rposition(|v| v.nr == z.index + 1) {
                        liste.remove(n);
                    }
                    neu.pruefen().map(|_| neu)
                };
                match neu {
                    Ok(neu) => {
                        let vorher = self.stand.clone();
                        self.stand.modell = Some(neu);
                        self.merke(vorher, "Stiegenhaus zuordnen");
                        z.wechseln(z.index);
                        self.melden(
                            crate::sprache::t(
                                "Bezug geändert. Strg+Z macht den Schritt rückgängig.",
                            ),
                            false,
                        );
                    }
                    Err(e) => z.fehler = e,
                }
            }
            _ => (),
        }
        self.platz.letzte_stiege = gemerkt;
        self.platz.rundgang = Some(z);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn begehung_oeffnen_suchen_zuordnen_und_zuruecknehmen() {
        let ctx = Context::default();
        let m = crate::atelier::begehung::tests::begehung();
        let mut app = App::neu(&ctx, m.plan(), false, None);
        app.lade_modell(m.clone());
        app.suche.wort = "Hof".into();
        assert!(app
            .befehle()
            .iter()
            .any(|e| e.contains("Stiegenhaus") && e.contains("Hof")));
        app.suche.wort.clear();
        app.begehung_zeigen();
        let frame = |app: &mut App, size: Vec2, events: Vec<Event>| {
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ctx| app.zeichnen(ctx),
            );
            let mut labels = BTreeMap::new();
            for shape in out.shapes {
                if let epaint::Shape::Text(t) = shape.shape {
                    labels.insert(t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5);
                }
            }
            labels
        };
        let gross = vec2(1440., 900.);
        for size in [vec2(720., 620.), vec2(1280., 720.), gross] {
            frame(&mut app, size, vec![]);
            let texte = frame(&mut app, size, vec![]);
            assert!(texte.contains_key("Zum Modell"));
            assert!(texte.keys().any(|t| t.contains("1 Sprachhinweis")));
        }
        let klick = |app: &mut App, label: &str| {
            let pos = frame(app, gross, vec![])[label];
            frame(app, gross, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    app,
                    gross,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        };
        klick(&mut app, "Bezüge in 3D");
        assert!(app.platz.rundgang.as_ref().unwrap().raum);
        klick(&mut app, "Lageplan");
        assert!(!app.platz.rundgang.as_ref().unwrap().raum);
        klick(&mut app, "Zuordnung bearbeiten");
        let z = app.platz.rundgang.as_mut().unwrap();
        assert!(z.bearbeiten);
        z.zuordnung = "W".into();
        z.notiz = "Testbeleg für die Korrektur".into();
        klick(&mut app, "Zuordnung sichern");
        assert!(app.offen());
        assert_eq!(app.modell().begehungen[0].wahl(0).unwrap().anker, ["W"]);
        assert_eq!(app.modell().waende, m.waende);
        app.rueck(false);
        assert_eq!(app.modell(), &m);
        assert!(!app.offen());
        app.rueck(true);
        assert!(app.offen());
        klick(&mut app, "Letzte Zuordnung zurücknehmen");
        assert_eq!(app.modell(), &m);
        assert!(app.abbruch(&ctx));
        if app.platz.rundgang.is_some() {
            app.abbruch(&ctx);
        }
        assert!(app.platz.rundgang.is_none());
        assert!(!app.offen());
    }
}
