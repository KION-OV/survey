//! Zwei getrennte Wege. Raumstudie als neues Projekt oder Messobjekte
//! zur Prüfung gegen einen geöffneten PLAN-Stand.
use super::arbeitsplatz::gegenueber::punkte::Formular;
use super::*;
use crate::{
    atelier::{
        messbuch::{self, Index, Ziel},
        zeichnung::Sicht,
        Modell,
    },
    spatial::{
        bruecke::{self, Auswahl, Bezug, Eintrag},
        Survey,
    },
};

#[derive(Default)]
pub(super) struct Platz {
    auswahl: Auswahl,
    bild: Option<(String, bruecke::Stand)>,
    ruecknahme: Option<(usize, String)>,
    quelle: Option<Aufmass>,
    vorschau: Option<(String, bruecke::Vorschau)>,
    fehler: String,
    filter: String,
}
struct Aufmass {
    path: PathBuf,
    m: Modell,
    wand: String,
    geschoss: String,
    lagebeleg: String,
    punkte: Formular,
    einpassen: bool,
    bestaetigt: bool,
}
impl Aufmass {
    fn neu(p: &Plan, s: &Survey, path: PathBuf, m: Modell, wand: String) -> Self {
        let links = Modell::referenz(p);
        let punkte = Formular::neu(&links, &m, [p.aktiv, 0]);
        let mut a = Self {
            path,
            m,
            wand: String::new(),
            geschoss: String::new(),
            lagebeleg: String::new(),
            punkte,
            einpassen: false,
            bestaetigt: false,
        };
        a.waehlen(s, &links, &wand);
        a
    }
    fn waehlen(&mut self, s: &Survey, links: &Modell, wand: &str) {
        self.wand = wand.to_owned();
        self.bestaetigt = false;
        if let Some(b) = s.aufmass_bezug(&self.m, wand) {
            self.geschoss = b.geschoss;
            self.lagebeleg = b.beleg;
            self.einpassen = b.passpunkte.is_some();
            if let Some(d) = b.passpunkte {
                self.punkte = Formular::laden(&d);
            }
        } else if let Some(w) = self.m.waende.iter().find(|w| w.id == wand) {
            if self.geschoss.is_empty() && self.punkte.lesen(false).is_err() {
                self.punkte = Formular::neu(links, &self.m, [0, w.ebene]);
            }
        }
    }
    fn bezug(&self) -> Result<Bezug, String> {
        if self.wand.is_empty() {
            return Err("Wand aus der Zeichnung wählen.".into());
        }
        if !self.bestaetigt {
            return Err("Projektbezug, Messrecht und Ausrichtung bestätigen.".into());
        }
        let punkte = if self.einpassen {
            Some(self.punkte.lesen(false)?)
        } else {
            None
        };
        let geschoss = punkte
            .as_ref()
            .map(|d| d.geschosse[0].clone())
            .unwrap_or_else(|| self.geschoss.clone());
        Ok(Bezug {
            geschoss,
            beleg: self.lagebeleg.clone(),
            passpunkte: punkte,
        })
    }
}
enum SchrittPlan {
    Nichts,
    Messlauf(Option<String>),
    ImModell(String, bool),
    Zeichnung(Modell, String, bool),
    Kandidat(Survey, String),
    Zurueck(Modell),
    Quelle,
}
fn zahl(v: Option<f64>) -> String {
    v.map(|z| format!("{z:.3} m").replace('.', crate::sprache::dezimal()))
        .unwrap_or_else(|| "offen".into())
}
fn waehlen(ui: &mut Ui, a: &mut Auswahl, eintrag: &Eintrag, m: &Modell) {
    let link = eintrag.zuordnung.as_ref();
    let mut neu = Auswahl {
        objekt: eintrag.id.clone(),
        geschoss: eintrag.level.clone(),
        ..Default::default()
    };
    if let Some(l) = link {
        neu.ziel = l.wand.clone();
        neu.bezug = l.bezug.clone();
        if let Some(w) = m.waende.iter().find(|w| w.id == l.wand) {
            neu.staffel = w.staffel.clone();
            neu.geschoss = m.ebenen[w.ebene].name.clone();
        } else if let Some(f) = m.flaechen.iter().find(|f| f.name == l.wand) {
            neu.staffel = f.staffel.clone();
            neu.geschoss = m.ebenen[f.ebene].name.clone();
        }
    }
    *a = neu;
    ui.ctx().request_repaint();
}
fn kandidat(ui: &mut Ui, a: &mut Auswahl, e: &Eintrag, m: &Modell) {
    let [x, y, z, theta, l, h, t] = e.geom;
    let platte = e.art == "Decke";
    ui.add_space(6.);
    ui.label(bold(format!("{} · {} · {}", e.art, e.id, e.level), 15.));
    ui.label(txt(crate::sprache::satz!(
        "X {x:.3} · Y {y:.3} · Z {z:.3} m · Richtung {theta:.2}° · {l:.3} × {h:.3} m · Dicke {}",
        zahl((t > 0.).then_some(t))
    )));
    ui.label(txt(&e.quelle));
    ui.add(Label::new(txt(crate::sprache::satz!("Stand {}", e.stand))).truncate())
        .on_hover_text(&e.stand);
    if !e.hinweis.is_empty() {
        ui.label(txt(&e.hinweis).color(WARNUNG));
    }
    let vorher = (a.geschoss.clone(), a.staffel.clone(), a.ziel.clone());
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_id_salt("zu_geschoss")
            .selected_text(crate::sprache::satz!("Geschoss · {}", a.geschoss))
            .show_ui(ui, |ui| {
                for e in &m.ebenen {
                    ui.selectable_value(
                        &mut a.geschoss,
                        e.name.clone(),
                        format!("{} · {}", e.name, zahl(e.z)),
                    );
                }
            });
        if !m.staffeln.is_empty() {
            ComboBox::from_id_salt("stufe")
                .selected_text(if a.staffel.is_empty() {
                    crate::sprache::t("Hauptteil")
                } else {
                    &a.staffel
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut a.staffel,
                        String::new(),
                        crate::sprache::t("Hauptteil"),
                    );
                    for v in &m.staffeln {
                        ui.selectable_value(
                            &mut a.staffel,
                            v.name.clone(),
                            format!("{} · {:+.3} m", v.name, m.dz(&v.name)),
                        );
                    }
                });
        }
        if let Some(link) = &e.zuordnung {
            ui.label(crate::sprache::satz!("Zuordnung · {}", link.wand));
        } else if !platte {
            ComboBox::from_id_salt("zielwand")
                .selected_text(if a.ziel.is_empty() {
                    crate::sprache::t("Neue Wand")
                } else {
                    a.ziel.as_str()
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut a.ziel, String::new(), crate::sprache::t("Neue Wand"));
                    for w in m
                        .waende
                        .iter()
                        .filter(|w| m.ebenen[w.ebene].name == a.geschoss && w.staffel == a.staffel)
                    {
                        ui.selectable_value(
                            &mut a.ziel,
                            w.id.clone(),
                            format!(
                                "{} · {:.3} m{}",
                                w.id,
                                w.laenge(),
                                if w.fixiert { " · fixiert" } else { "" }
                            ),
                        );
                    }
                });
        }
    });
    if vorher != (a.geschoss.clone(), a.staffel.clone(), a.ziel.clone()) {
        if (vorher.0 != a.geschoss || vorher.1 != a.staffel) && e.zuordnung.is_none() {
            a.ziel.clear();
        }
        a.oeffnungen.clear();
        a.bestaetigt = false;
        a.achse = false;
        a.masse = false;
    }
    if platte {
        ui.checkbox(
            &mut a.platte_oben,
            crate::sprache::t("Gemessen wurde die Oberkante der Platte"),
        );
        ui.label(txt(
            "Bei gemessener Unterkante ist die separate Plattendicke erforderlich.",
        ));
    } else {
        if let Some(e) = m.ebenen.iter().find(|e| e.name == a.geschoss) {
            if let Some(ziel) = e.z.map(|v| v + m.dz(&a.staffel)) {
                ui.label(
                    txt(crate::sprache::satz!(
                        "Wandfuß im Modell {ziel:.3} m · Abweichung {:+.2} mm",
                        (z - ziel) * 1000.
                    ))
                    .color(if (z - ziel).abs() > 0.001 { RED } else { SUB }),
                );
            }
        }
        let wand = m.waende.iter().find(|w| w.id == a.ziel);
        if wand.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut a.achse, crate::sprache::t("Achse übernehmen"));
                ui.checkbox(
                    &mut a.masse,
                    crate::sprache::t("Höhe und belegte Dicke übernehmen"),
                );
            });
        }
        if t == 0. && (a.ziel.is_empty() || a.achse) {
            ui.checkbox(
                &mut a.sichtlinie,
                crate::sprache::t(
                    "Nur die gemessene Vorderkante zeichnen. Die Wandachse ist noch offen.",
                ),
            );
        }
        if !e.loecher.is_empty() {
            ui.label(bold("Öffnungen einzeln zuordnen", 14.));
            ui.label(txt("Vorhandene Öffnungen ohne Zuordnung bleiben erhalten. Unvollständige Laibungen zuerst im Messlauf ergänzen."));
            ScrollArea::vertical()
                .id_salt("import_oeffnungen")
                .max_height(240.)
                .show(ui, |ui| {
                    for (id, art, [ab, z, w, h], bestaetigt) in &e.loecher {
                        let mut nehmen = a.oeffnungen.contains_key(id);
                        ui.push_id(id, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let text = format!(
                                    "{art} · ab {ab:.3} · Brüstung {z:.3} · {} × {}",
                                    zahl((*w > 0.).then_some(*w)),
                                    zahl((*h > 0.).then_some(*h))
                                );
                                if ui.checkbox(&mut nehmen, text).on_hover_text(id).changed() {
                                    if nehmen {
                                        let ziel = e
                                            .zuordnung
                                            .as_ref()
                                            .and_then(|l| l.oeffnungen.get(id))
                                            .cloned()
                                            .unwrap_or_default();
                                        a.oeffnungen.insert(id.clone(), ziel);
                                    } else {
                                        a.oeffnungen.remove(id);
                                    }
                                }
                                if !*bestaetigt {
                                    ui.label(txt("Rand offen").color(WARNUNG));
                                }
                                if let (Some(w), Some(slot)) = (wand, a.oeffnungen.get_mut(id)) {
                                    ComboBox::from_id_salt("ziel")
                                        .selected_text(if slot.is_empty() {
                                            crate::sprache::t("Neu")
                                        } else {
                                            slot.as_str()
                                        })
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(
                                                slot,
                                                String::new(),
                                                crate::sprache::t("Neu"),
                                            );
                                            for o in &w.oeffnungen {
                                                ui.selectable_value(
                                                    slot,
                                                    o.id.clone(),
                                                    crate::sprache::satz!(
                                                        "{} · {} ab {:.3} m",
                                                        o.id,
                                                        o.art,
                                                        o.ab
                                                    ),
                                                );
                                            }
                                        });
                                }
                            })
                        });
                    }
                });
        }
    }
    ui.add(
        TextEdit::singleline(&mut a.bezug)
            .desired_width(f32::INFINITY)
            .hint_text(crate::sprache::t(
                "Beleg für die Lage im Modell, z. B. Kennung des Passpunktprotokolls",
            ))
            .char_limit(1024),
    );
    ui.checkbox(
        &mut a.bestaetigt,
        crate::sprache::t("Gleiches XYZ-System und Geschoss geprüft. Ich darf diese Daten für das Aufmaß verwenden."),
    );
    if e.zuordnung.is_some() {
        ui.checkbox(
            &mut a.geaendert_bestaetigt,
            crate::sprache::t(
                "Im Modell bearbeitete Werte nach dem Vergleich ausdrücklich ersetzen",
            ),
        );
    }
}

impl Platz {
    pub(super) fn aktualisieren(&mut self) {
        self.bild = None;
        self.vorschau = None;
        self.fehler.clear();
        self.ruecknahme = None;
    }
    fn zeichnung(&mut self, ui: &mut Ui, m: &Modell, s: &Survey) -> SchrittPlan {
        let mut aktion = SchrittPlan::Nichts;
        let liste = s.zeichnungsquellen(m);
        if liste.is_empty() {
            ui.label(crate::sprache::t("Noch keine Messfläche im räumlichen Aufmaß. Aufnahmen einpassen oder einen Umriss und unabhängige Kontrollpunkte von Hand eingeben."));
            if ui
                .add(aktionstaste(crate::sprache::t("Zum räumlichen Aufmaß")))
                .clicked()
            {
                aktion = SchrittPlan::Messlauf(None);
            }
        } else {
            let alt = self.auswahl.clone();
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("messwand")
                    .width(275.)
                    .selected_text(
                        liste
                            .iter()
                            .find(|e| e.id == self.auswahl.objekt)
                            .map(|e| format!("{} · {}", e.art, e.id))
                            .unwrap_or_else(|| "Messobjekt auswählen".into()),
                    )
                    .show_ui(ui, |ui| {
                        for e in &liste {
                            if ui
                                .selectable_label(
                                    self.auswahl.objekt == e.id,
                                    format!(
                                        "{} · {} · {}{}",
                                        e.level,
                                        e.art,
                                        e.id,
                                        if e.zuordnung.is_some() {
                                            " · verknüpft"
                                        } else {
                                            ""
                                        }
                                    ),
                                )
                                .clicked()
                            {
                                waehlen(ui, &mut self.auswahl, e, m);
                            }
                        }
                    });
                if ui.button(crate::sprache::t("Im Messlauf prüfen")).clicked() {
                    aktion = SchrittPlan::Messlauf(
                        (!self.auswahl.objekt.is_empty()).then(|| self.auswahl.objekt.clone()),
                    );
                }
            });
            if let Some(e) = liste.iter().find(|e| e.id == self.auswahl.objekt) {
                kandidat(ui, &mut self.auswahl, e, m);
                if alt != self.auswahl {
                    self.aktualisieren();
                }
                if primary(ui, crate::sprache::t("Übernahme vorbereiten")).clicked() {
                    self.aktualisieren();
                    match s.in_zeichnung(m, &self.auswahl) {
                        Ok(stand) => {
                            self.bild = Some((messbuch::digest(&(m, s, &self.auswahl)), stand))
                        }
                        Err(f) => self.fehler = f,
                    }
                }
                if let Some((basis, v)) = &self.bild {
                    ui.separator();
                    ui.label(title(&crate::sprache::satz!("Vorschau · {}", v.ziel), 18.));
                    for t in &v.protokoll {
                        ui.label(crate::sprache::meldung(t));
                    }
                    for t in &v.hinweise {
                        ui.label(txt(crate::sprache::meldung(t)).color(WARNUNG));
                    }
                    if primary(ui, crate::sprache::t("Ins Aufmaß übernehmen")).clicked() {
                        if *basis != messbuch::digest(&(m, s, &self.auswahl)) {
                            self.fehler = "Ausgangsstand geändert. Vorschau erneut prüfen.".into();
                        } else {
                            match s.in_zeichnung(m, &self.auswahl) {
                                Ok(stand) if stand.modell == v.modell => {
                                    aktion = SchrittPlan::Zeichnung(
                                        stand.modell,
                                        stand.ziel,
                                        stand.platte,
                                    )
                                }
                                Ok(_) => {
                                    self.fehler =
                                        "Abweichende Geometrie. Vorschau aktualisieren.".into()
                                }
                                Err(e) => self.fehler = e,
                            }
                        }
                    }
                }
            }
        }
        if !self.fehler.is_empty() {
            ui.label(txt(&self.fehler).color(RED));
        }
        if !m.messimporte.is_empty() {
            ui.separator();
            ui.label(bold("Übernahmen im Aufmaß", 15.));
            for (ix, l) in m.messimporte.iter().enumerate().rev() {
                ui.push_id(ix, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "#{} · {} · {} · {}",
                            ix + 1,
                            l.wand,
                            l.objekt,
                            l.bezug
                        ));
                        if l.zurueckgenommen {
                            ui.label(txt("Zurückgenommen"));
                            return;
                        }
                        if ui.button(crate::sprache::t("Im Modell")).clicked() {
                            aktion = SchrittPlan::ImModell(l.wand.clone(), l.platte);
                        }
                        if ui.button(crate::sprache::t("Rücknahme …")).clicked() {
                            self.ruecknahme = Some((ix, messbuch::digest(m)));
                        }
                    });
                    if let Some((k, basis)) = &self.ruecknahme {
                        if *k == ix {
                            match bruecke::zurueck(m, ix) {
                                Err(e) => {
                                    ui.label(txt(e).color(WARNUNG));
                                }
                                Ok(alt) => {
                                    let text = if l.vorher.is_some() || l.platte_vorher.is_some() {
                                        "Früheren Stand wiederherstellen"
                                    } else {
                                        "Eingefügtes Bauteil entfernen"
                                    };
                                    ui.label(txt(
                                        "Der Messlauf und die übrigen Bauteile bleiben erhalten.",
                                    ));
                                    if ui.button(crate::sprache::t(text)).clicked()
                                        && *basis == messbuch::digest(m)
                                    {
                                        aktion = SchrittPlan::Zurueck(alt);
                                    }
                                }
                            }
                            if ui.small_button(crate::sprache::t("Abbrechen")).clicked() {
                                self.ruecknahme = None;
                            }
                        }
                    }
                });
            }
        }
        aktion
    }
    fn bestand(&mut self, ui: &mut Ui, p: &Plan, s: &Survey, links: &Modell) -> SchrittPlan {
        let mut aktion = SchrittPlan::Nichts;
        ui.label(bold(format!("{} · {}", p.name, p.bezug.revision), 16.));
        ui.label(txt(s.auftragsstatus(p)));
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(crate::sprache::t("Auftrag und Messlauf"))
                .clicked()
            {
                aktion = SchrittPlan::Messlauf(None);
            }
            if ui
                .button(crate::sprache::t("Eigenes Aufmaß laden …"))
                .clicked()
            {
                aktion = SchrittPlan::Quelle;
            }
        });
        let Some(q) = &mut self.quelle else {
            ui.label(txt("Gespeicherte Zeichnung auswählen. Jede Wand wird einzeln mit ihren Belegen und Kontrollen zugeordnet."));
            if !self.fehler.is_empty() {
                ui.label(txt(&self.fehler).color(RED));
            }
            return aktion;
        };
        ui.separator();
        ui.label(title(&q.m.name, 18.))
            .on_hover_text(q.path.display().to_string());
        ui.label(txt(messbuch::kurz(&q.m)));
        let mut neu = None;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.filter)
                    .desired_width(150.)
                    .hint_text(crate::sprache::t("Wand oder Etage")),
            );
            ComboBox::from_id_salt("quelle_wand")
                .width(220.)
                .selected_text(if q.wand.is_empty() {
                    crate::sprache::t("Wand auswählen")
                } else {
                    &q.wand
                })
                .show_ui(ui, |ui| {
                    let filter = self.filter.trim().to_lowercase();
                    for w in &q.m.waende {
                        let txt = format!(
                            "{} · {} · {} Öffnungen",
                            w.id,
                            q.m.ebenen[w.ebene].name,
                            w.oeffnungen.len()
                        );
                        if txt.to_lowercase().contains(&filter)
                            && ui.selectable_label(w.id == q.wand, &txt).clicked()
                        {
                            neu = Some(w.id.clone());
                        }
                    }
                });
        });
        if let Some(w) = neu {
            q.waehlen(s, links, &w);
            self.vorschau = None;
            self.fehler.clear();
        }
        let index = Index::neu(&q.m);
        let Some(w) = index.wand(&q.wand) else {
            return aktion;
        };
        let ziele = [
            Ziel::Wand(w.id.clone()),
            Ziel::Dicke(w.id.clone()),
            Ziel::Lage(w.id.clone()),
        ]
        .into_iter()
        .chain(
            w.oeffnungen
                .iter()
                .map(|o| Ziel::Oeffnung(w.id.clone(), o.id.clone())),
        );
        let mut offen = Vec::new();
        for z in ziele {
            if let Some(f) = index.ergebnis(&z).and_then(|e| e.fehler()) {
                offen.push(f);
            }
        }
        if !offen.is_empty() {
            ui.label(
                txt(crate::sprache::satz!(
                    "{} Maßgruppen vor der Bestandsänderung im eigenen Aufmaß prüfen.",
                    offen.len()
                ))
                .color(WARNUNG),
            );
            for t in &offen {
                ui.label(crate::sprache::meldung(t));
            }
        }
        ui.label(crate::sprache::satz!(
            "Wand {} · {} · Fuß {} · Höhe {} · Dicke {}",
            w.id,
            q.m.ebenen[w.ebene].name,
            zahl(q.m.wandfuss(w)),
            zahl(q.m.wandhoehe(w)),
            zahl(w.dicke)
        ));
        let alt = (
            q.geschoss.clone(),
            q.einpassen,
            q.punkte.clone(),
            q.lagebeleg.clone(),
        );
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut q.einpassen,
                false,
                crate::sprache::t("Gemeinsamer Bezug"),
            );
            ui.selectable_value(
                &mut q.einpassen,
                true,
                crate::sprache::t("Über Passpunkte einpassen"),
            );
        });
        if q.einpassen {
            q.punkte.zeigen(ui, links, &q.m);
            if let Ok(e) = q.punkte.lesen(false) {
                match e.rechnen(["m", "m"]) {
                    Ok(pass) => {
                        ui.label(txt(crate::sprache::satz!("Drehung {:.3}° · XYZ-Versatz ({:.3}, {:.3}, {:.3}) m · Kontrolle {:.2} mm",pass.winkel.to_degrees(),pass.versatz[0],pass.versatz[1],pass.versatz[2],1000.*pass.max_kontrolle)).color(if pass.eingehalten(e.grenze_m){GUT}else{RED}));
                        q.geschoss = e.geschosse[0].clone();
                    }
                    Err(e) => {
                        ui.label(txt(e).color(RED));
                    }
                }
            }
        } else {
            ComboBox::from_id_salt("zielgeschoss")
                .selected_text(if q.geschoss.is_empty() {
                    crate::sprache::t("PLAN-Geschoss wählen")
                } else {
                    &q.geschoss
                })
                .show_ui(ui, |ui| {
                    for (k, name) in p.ebenen.iter().enumerate() {
                        ui.selectable_value(&mut q.geschoss, name.clone(), p.ebenentext(k));
                    }
                });
            if let Some(e) = p.ebene(&q.geschoss) {
                if let Some((soll, ist)) = e.z.zip(q.m.wandfuss(w)) {
                    ui.label(
                        txt(crate::sprache::satz!(
                            "OK Fußboden {soll:.3} m · Abweichung {:+.2} mm",
                            1000. * (ist - soll)
                        ))
                        .color(if (ist - soll).abs() > 0.001 {
                            RED
                        } else {
                            SUB
                        }),
                    );
                }
            }
        }
        ui.add(
            TextEdit::singleline(&mut q.lagebeleg)
                .hint_text(crate::sprache::t(
                    "Beleg für Achsrichtung, Höhenbezug und Projektzuordnung",
                ))
                .desired_width(f32::INFINITY)
                .char_limit(1024),
        );
        if alt
            != (
                q.geschoss.clone(),
                q.einpassen,
                q.punkte.clone(),
                q.lagebeleg.clone(),
            )
        {
            q.bestaetigt = false;
            self.vorschau = None;
            self.fehler.clear();
        }
        if ui
            .checkbox(
                &mut q.bestaetigt,
                crate::sprache::t("Projekt, Koordinaten und Nutzungsrecht für das Aufmaß geprüft"),
            )
            .changed()
        {
            self.vorschau = None;
        }
        if ui
            .add_enabled(
                offen.is_empty(),
                Button::new(crate::sprache::t("Bestandsänderung vorbereiten")),
            )
            .clicked()
        {
            self.fehler.clear();
            self.vorschau = None;
            match q
                .bezug()
                .and_then(|b| s.vorschlag_aus_zeichnung(p, &q.path, &q.m, &q.wand, &b))
            {
                Ok(v) => self.vorschau = Some((messbuch::digest(&(s, &p.bezug)), v)),
                Err(e) => self.fehler = e,
            }
        }
        if let Some((basis, v)) = &self.vorschau {
            ui.separator();
            let [x, y, z, theta, l, h, t] = v.lage;
            ui.label(title(
                &format!("{} · {}", crate::sprache::t(&v.status), v.id),
                18.,
            ));
            ui.label(crate::sprache::satz!("Vorderkante ({x:.3}, {y:.3}, {z:.3}) m · Richtung {theta:.2}° · Länge {l:.3} m · Höhe {h:.3} m · Dicke {t:.3} m"));
            ui.label(crate::sprache::meldung(&v.nachweis));
            for (art, [ab, br, breite, hoehe]) in &v.oeffnungen {
                let art = crate::sprache::t(art);
                ui.label(crate::sprache::satz!(
                    "{art} · Station {ab:.3} m · Brüstung {br:.3} m · {breite:.3} × {hoehe:.3} m"
                ));
            }
            for t in &v.hinweise {
                ui.label(txt(crate::sprache::meldung(t)).color(WARNUNG));
            }
            ui.label(txt("Diese Übernahme legt einen lokalen Kandidaten an. Vor der Rückgabe Zielwand, Öffnungen und Richtung im Messlauf ausdrücklich bestimmen."));
            if primary(ui, crate::sprache::t("Im Messlauf weiterprüfen")).clicked() {
                if *basis != messbuch::digest(&(s, &p.bezug)) {
                    self.fehler =
                        "PLAN-Stand oder Messlauf geändert. Bitte die Vorschau neu berechnen."
                            .into();
                } else {
                    match v
                        .ergebnis
                        .kontrolliere_zeichnung(&v.kennung)
                        .and_then(|_| crate::spatial::bruecke::quelle_pruefen(p))
                    {
                        Err(f) => self.fehler = f,
                        Ok(()) => {
                            aktion = SchrittPlan::Kandidat(v.ergebnis.clone(), v.kennung.clone())
                        }
                    }
                }
            }
        }
        if !self.fehler.is_empty() {
            ui.label(txt(&self.fehler).color(RED));
        }
        aktion
    }
}

impl App {
    pub(super) fn aufmass_zuordnen(&mut self, path: PathBuf, wand: String) {
        self.transfer.aktualisieren();
        match entwurf::eigen(&path).and_then(|q| {
            q.and_then(|(_, s)| s.modell)
                .ok_or("Bitte ein eigenständiges Aufmaß wählen.".into())
        }) {
            Ok(m) => {
                self.transfer.quelle = Some(Aufmass::neu(
                    &self.plan,
                    &self.stand.fach.survey,
                    path,
                    m,
                    wand,
                ));
                self.weg(Seite::Uebergabe);
            }
            Err(e) => self.melden(e, true),
        }
    }
    fn ziel_anzeigen(&mut self, ziel: &str, platte: bool) {
        let Some(m) = &self.stand.modell else { return };
        if platte {
            let Some(k) = m.flaechen.iter().find(|f| f.name == ziel).map(|p| p.ebene) else {
                self.melden(crate::sprache::t("Platte nicht mehr im Modell."), true);
                return;
            };
            self.platz.blatt.ebene(k);
            self.platz.blatt.ansicht(Sicht::Raum);
        } else {
            let Some(k) = m.waende.iter().position(|w| w.id == ziel) else {
                self.melden(crate::sprache::t("Wand nicht mehr im Modell."), true);
                return;
            };
            self.bauteil_zeigen(k, None, true);
            self.platz.blatt.ansicht(Sicht::Grundriss);
        }
        self.ansicht.liste = false;
        self.platz.karte_schliessen();
        if self.platz.belege.aktiv {
            self.platz.belege.zu(&mut self.platz.blatt);
        }
        self.platz.blatt.fit();
        self.weg(Seite::Modell);
    }
    fn messlauf_oeffnen(&mut self, id: Option<String>) {
        let alt = self.stand.clone();
        let s = &mut self.stand.fach.survey;
        if let Some(id) = id {
            if let Err(e) = s.bearbeite_objekt(&id) {
                self.melden(e, true);
                return;
            }
        }
        s.detail = false;
        self.merke(alt, "Messobjekt auswählen");
        self.weg(Seite::Arbeit);
    }
    pub(super) fn uebergabeseite(&mut self, ui: &mut Ui, c: &Context) {
        let eigen = self.stand.modell.is_some();
        let mut aktion = SchrittPlan::Nichts;
        if self.messplatz.offen() {
            ui.label(
                txt("Vor der Übergabe die Eingabe im Messbuch eintragen oder verwerfen.")
                    .color(WARNUNG),
            );
            if ui
                .button(crate::sprache::t("Offene Messung anzeigen"))
                .clicked()
            {
                self.weg(Seite::Pruefung);
            }
            return;
        }
        if self
            .stand
            .modell
            .as_ref()
            .is_some_and(|m| self.platz.agent.vorschau(m).is_some())
        {
            ui.label(
                txt("Vor der Übergabe den Vorschlag im Agenten übernehmen oder verwerfen.")
                    .color(WARNUNG),
            );
            if ui.button(crate::sprache::t("Vorschlag ansehen")).clicked() {
                self.weg(Seite::Modell);
                self.platz.panel = Panel::Agent;
            }
            return;
        }
        if eigen {
            ui.horizontal_wrapped(|ui| {
                ui.label(bold("Prüfstand", 14.));
                ui.label(txt(messbuch::kurz(self.stand.modell.as_ref().unwrap())));
                if ui.button(crate::sprache::t("Maße prüfen")).clicked() {
                    self.weg(Seite::Pruefung);
                }
            });
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(title("Messlauf ins Aufmaß übernehmen", 17.));
                aktion = self.transfer.zeichnung(
                    ui,
                    self.stand.modell.as_ref().unwrap(),
                    &self.stand.fach.survey,
                );
            });
            ui.add_space(8.);
            card().show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.label(title("Neues Projekt in PLAN",17.));
                ui.label(txt("Eine neue Zeichnung oder Raumstudie anlegen. Annahmen bleiben im Prüfbericht sichtbar. Keine Bestandsänderung."));
                self.plan_menue(ui);
            });
            ui.add_space(8.);
            card().show(ui,|ui|{
                ui.set_width(ui.available_width());
                ui.label(title("Änderung am Bestand vorbereiten",17.));
                ui.label(txt("Öffne den aktuellen PLAN-Stand schreibgeschützt. Du kannst bestätigte Messreihen des gespeicherten Aufmaßes zuordnen und als Entwurf für den gewählten Auftrag vorbereiten."));
                if self.offen()||self.dateiname.is_none(){
                    if ui.button(crate::sprache::t("Zuerst Aufmaß speichern …")).clicked(){self.nach_eingabe(Aktion::Sichern, c);}
                }
                if ui.add_enabled(!self.offen()&&self.dateiname.is_some(),Button::new(crate::sprache::t("PLAN-Stand auswählen …"))).on_disabled_hover_text(crate::sprache::t("Zuerst das Aufmaß speichern.")).clicked(){
                    if let Some(p)=rfd::FileDialog::new().add_filter("KIONOV.plan",&["kplan"]).pick_file(){
                        let w=self.stand.modell.as_ref().and_then(|m|self.platz.blatt.objekt(m)).map(|w|w.id.clone()).unwrap_or_default();
                        let quelle=self.dateiname.clone();
                        self.anfordern(Aktion::Pfad(p),c);
                        if let Some(a)=&mut self.auftrag{a.aufmass=quelle.map(|q|(q,w));}
                    }
                }
            });
        } else if self.plan.bezug.beispiel || self.plan.path.is_none() {
            ui.label(txt("Für eigene Messungen ein Aufmaß anlegen. Für den Bestand die aktuelle PLAN-Datei öffnen."));
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(aktionstaste(crate::sprache::t("Projekt öffnen …")))
                    .clicked()
                {
                    self.anfordern(Aktion::Oeffnen(Datei::Plan), c);
                }
                if ui.button(crate::sprache::t("Neues Aufmaß")).clicked() {
                    self.anfordern(Aktion::Neu, c);
                }
            });
        } else {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                aktion = self.transfer.bestand(
                    ui,
                    &self.plan,
                    &self.stand.fach.survey,
                    &self.platz.basis,
                );
            });
            ui.add_space(8.);
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(title("Entwürfe für PLAN", 17.));
                let alt = self.stand.clone();
                self.stand.fach.survey.rueckgabebereich(ui, &self.plan);
                self.merke(alt, "PLAN-Entwurf und Zuordnungen");
            });
        }
        match aktion {
            SchrittPlan::Nichts => (),
            SchrittPlan::Messlauf(id) => self.messlauf_oeffnen(id),
            SchrittPlan::ImModell(id, p) => self.ziel_anzeigen(&id, p),
            SchrittPlan::Zeichnung(m, id, p) => {
                let alt = self.stand.clone();
                self.stand.modell = Some(m);
                self.stand.vorschlag = None;
                self.merke(alt, &format!("Messlauf übernehmen · {id}"));
                self.transfer = Default::default();
                self.ziel_anzeigen(&id, p);
                self.melden(crate::sprache::t("Messobjekt als Zeichnung übernommen. Herkunft und Kontrollen im Messbuch prüfen."),false);
            }
            SchrittPlan::Zurueck(m) => {
                let alt = self.stand.clone();
                self.stand.modell = Some(m);
                self.stand.vorschlag = None;
                self.merke(alt, "Übernahme aus Messlauf zurücknehmen");
                self.transfer = Default::default();
                self.platz.blatt.wahl(None, None);
                self.melden(
                    crate::sprache::t("Übernahme zurückgenommen. Messlauf beibehalten."),
                    false,
                );
            }
            SchrittPlan::Kandidat(s, id) => {
                let alt = self.stand.clone();
                self.stand.fach.survey = s;
                self.stand.vorschlag = None;
                self.merke(alt, &format!("Zeichnung für PLAN · {id}"));
                self.transfer.aktualisieren();
                self.messlauf_oeffnen(Some(id));
                self.melden(crate::sprache::t("Messwand zugeordnet. Zielwand, Achse und Öffnungen prüfen. Es wurde nichts an PLAN übergeben."),false);
            }
            SchrittPlan::Quelle => {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter(crate::sprache::t("Eigenes SURVEY-Aufmaß"), &["json"])
                    .pick_file()
                {
                    self.aufmass_zuordnen(p, String::new());
                }
            }
        }
    }
}
