//! Gemeinsamer Arbeitsbereich innerhalb des bisherigen Modellvergleichs.
//! Bis zur ausdrücklichen Übernahme bleiben alle Eingaben in dieser Ansicht.
use super::{punkte::Formular, *};
use crate::atelier::abgleich::{self, Aenderung, Mass, Objekt, Pruefung};

#[derive(Default, PartialEq, Clone, Copy, Hash)]
enum Seite {
    #[default]
    Eingabe,
    Vergleich,
    Verlauf,
}

#[derive(Default)]
pub(super) struct Editor {
    pub offen: bool,
    pub verwerfen: bool,
    pub bezug: Option<deckung::Bezug>,
    initial: Option<Formular>,
    formular: Formular,
    seite: Seite,
    pruefung: Option<Pruefung>,
    ziel: Auswahl,
    vorschau: Option<Aenderung>,
    hinweis: String,
    fehler: String,
    suche: String,
    konflikte: bool,
}

#[derive(Default)]
struct Auswahl {
    paar: Option<usize>,
    mass: Option<Mass>,
    beleg: String,
    bestaetigt: bool,
}

impl Editor {
    pub fn oeffnen(&mut self, a: &Modell, b: &Modell, links: &Blatt, rechts: &Blatt) {
        self.offen = true;
        if self.initial.is_none() {
            if let Some(i) = a.bezugspaare.iter().rposition(|e| e.passt_zu(a, b)) {
                self.laden(a, b, i);
            } else {
                self.formular = Formular::neu(a, b, [links.ebene, rechts.ebene]);
                self.initial = Some(self.formular.clone());
            }
        }
        if self
            .pruefung
            .as_ref()
            .is_some_and(|p| !p.eintrag.aktuell(a, b))
        {
            self.eingabe_geaendert();
            self.hinweis = "Der Modellstand hat sich geändert. Punkte und Höhen neu prüfen.".into();
        }
    }

    fn laden(&mut self, a: &Modell, b: &Modell, i: usize) {
        let e = &a.bezugspaare[i];
        self.eingabe_geaendert();
        self.formular = Formular::laden(&e.eingabe);
        self.initial = Some(self.formular.clone());
        self.hinweis = if e.aktuell(a, b) {
            format!(
                "Bezug Nr. {} geladen. Die Zuordnung für diese Sitzung prüfen.",
                i + 1
            )
        } else {
            format!("Bezug Nr. {} stammt aus einem anderen Bearbeitungsstand. Geschosse, Einheiten, Punkte und Belege erneut prüfen.",i+1)
        };
    }

    fn eingabe_geaendert(&mut self) {
        self.seite = Seite::Eingabe;
        self.ziel = Auswahl::default();
        self.pruefung = None;
        self.bezug = None;
        self.vorschau = None;
        self.fehler.clear();
        self.hinweis.clear();
    }

    fn offen_geaendert(&self) -> bool {
        self.initial.as_ref().is_some_and(|v| v != &self.formular)
            || !self.ziel.beleg.trim().is_empty()
            || self.vorschau.is_some()
    }

    /// Esc nimmt zuerst die Vorschau oder die vorübergehende Ansicht zurück.
    pub fn abbrechen(&mut self) -> bool {
        if self.verwerfen {
            self.verwerfen = false;
        } else if self.vorschau.take().is_some() {
            self.fehler.clear();
        } else if self.offen {
            self.offen = false;
        } else if self.offen_geaendert() {
            self.verwerfen = true;
        } else {
            return false;
        }
        true
    }

    pub fn schliessen(&mut self) -> bool {
        self.verwerfen = self.offen_geaendert();
        !self.verwerfen
    }

    fn vorbereiten(&mut self, ergebnis: Result<Aenderung, String>) {
        self.fehler.clear();
        match ergebnis {
            Ok(v) => self.vorschau = Some(v),
            Err(s) => self.fehler = s,
        }
    }

    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        a: &mut Modell,
        b: &Modell,
        links: &mut Blatt,
        rechts: &mut Blatt,
    ) -> bool {
        if self.verwerfen {
            ui.label(bold("Ungesicherte Angaben im Modellabgleich", 16.));
            ui.label(crate::sprache::t("Die eingegebenen Punkte oder der Vorschlag wurden noch nicht in den linken Entwurf übernommen."));
            let mut zu = false;
            ui.horizontal_wrapped(|ui| {
                if ui.button(crate::sprache::t("Weiterbearbeiten")).clicked() {
                    self.verwerfen = false;
                    self.offen = true;
                }
                zu = ui
                    .button(crate::sprache::t("Eingaben verwerfen und schließen"))
                    .clicked();
            });
            return zu;
        }
        if self.vorschau.is_some() {
            return self.vorschau_zeigen(ui, a, b);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::sprache::t("Zu den Modellen")).clicked() {
                self.offen = false;
            }
            if ui
                .add_enabled(
                    self.ziel.beleg.trim().is_empty(),
                    SelectableLabel::new(
                        self.seite == Seite::Eingabe,
                        crate::sprache::t("Passpunkte"),
                    ),
                )
                .on_disabled_hover_text(crate::sprache::t(
                    "Vor dem Wechsel den Maßbeleg übernehmen oder verwerfen.",
                ))
                .clicked()
            {
                self.seite = Seite::Eingabe;
            }
            if ui
                .add_enabled(
                    self.pruefung.is_some(),
                    SelectableLabel::new(
                        self.seite == Seite::Vergleich,
                        crate::sprache::t("Abweichungen"),
                    ),
                )
                .clicked()
            {
                self.seite = Seite::Vergleich;
            }
            ui.selectable_value(
                &mut self.seite,
                Seite::Verlauf,
                crate::sprache::satz!("Verlauf ({})", a.bezugspaare.len()),
            );
        });
        ui.label(txt(crate::sprache::satz!(
            "Links · {} (Entwurf)     ↔     Rechts · {} (nur lesen)",
            a.name,
            b.name
        )));
        let mut pruefen = false;
        let mut merken = false;
        if self.seite == Seite::Eingabe {
            ui.horizontal_wrapped(|ui| {
                pruefen = ui.button(crate::sprache::t("Zuordnung prüfen")).clicked();
                if self.initial.as_ref().is_some_and(|v| v != &self.formular) {
                    ui.label(txt("Eingaben noch nicht im Entwurf").color(WARNUNG));
                    if ui
                        .small_button(crate::sprache::t("Eingaben zurücksetzen"))
                        .clicked()
                    {
                        self.formular = self.initial.clone().unwrap_or_default();
                        self.eingabe_geaendert();
                    }
                }
            });
            if !self.hinweis.is_empty() {
                ui.label(txt(&self.hinweis).color(WARNUNG));
            }
        } else if self.seite == Seite::Vergleich {
            ui.horizontal_wrapped(|ui| {
                merken = ui
                    .add_enabled(
                        self.ziel.beleg.trim().is_empty(),
                        Button::new(crate::sprache::t("Bezug im Entwurf ablegen …")),
                    )
                    .on_disabled_hover_text(crate::sprache::t(
                        "Den Maßvorschlag übernehmen oder zuerst den Beleg verwerfen.",
                    ))
                    .clicked();
                ui.label(txt("Eine Maßkorrektur speichert den Bezug mit."));
            });
        }
        if !self.fehler.is_empty() {
            ui.label(txt(&self.fehler).color(RED));
        }
        ui.separator();
        ScrollArea::vertical()
            .id_salt(("modellabgleich", self.seite))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                match self.seite {
                    Seite::Eingabe => {
                        let vorher = self.formular.clone();
                        self.formular.zeigen(ui, a, b);
                        if vorher != self.formular {
                            self.eingabe_geaendert();
                        }
                    }
                    Seite::Vergleich => self.abweichungen(ui, a, b, links, rechts),
                    Seite::Verlauf => self.verlauf(ui, a, b),
                }
            });
        if pruefen {
            self.eingabe_geaendert();
            match self
                .formular
                .lesen(a.einheit == "relativ" || b.einheit == "relativ")
                .and_then(|e| abgleich::berechnen(a, b, e))
            {
                Err(s) => self.fehler = s,
                Ok(p) => {
                    self.seite = Seite::Vergleich;
                    self.bezug = deckung::Bezug::neu(a, b, &p);
                    self.pruefung = Some(p);
                    self.suche.clear();
                    self.konflikte = false;
                }
            }
        }
        if merken {
            if let Some(p) = &self.pruefung {
                let schritt = p.merken(a, b);
                self.vorbereiten(schritt);
            }
        }
        false
    }

    fn vorschau_zeigen(&mut self, ui: &mut Ui, a: &mut Modell, b: &Modell) -> bool {
        let mut ja = false;
        let mut nein = false;
        ScrollArea::vertical().id_salt("vergleich_vorschau").show(ui,|ui| {
            ui.label(title("Vorschau im linken Entwurf",18.));
            if let Some(v) = &self.vorschau {
                ui.label(&v.text);
            }
            ui.label(txt("Der rechte Stand bleibt unverändert. Die Änderung ist nach der Übernahme mit Strg+Z rückgängig zu machen. Das Aufmaß anschließend mit Strg+S speichern."));
            ui.horizontal_wrapped(|ui| {
                ja = ui.button(crate::sprache::t("Links übernehmen")).clicked();
                nein = ui.button(crate::sprache::t("Abbrechen")).clicked();
            });
        });
        if ja {
            if let Some(v) = self.vorschau.take() {
                match v.uebernehmen(a, b) {
                    Ok(()) => return true,
                    Err(s) => self.fehler = s,
                }
            }
        } else if nein {
            self.vorschau = None;
        }
        false
    }

    fn verlauf(&mut self, ui: &mut Ui, a: &Modell, b: &Modell) {
        if a.bezugspaare.is_empty() {
            ui.label(crate::sprache::t(
                "Für diesen Entwurf gibt es noch keine gespeicherten Zuordnungen oder Korrekturen.",
            ));
            return;
        }
        ui.label(txt("Die Revisionen beziehen sich auf die beiden Ausgangsstände. Nach einer Änderung die Punkte erneut prüfen. Eine Rücknahme prüft separat das betroffene Maß."));
        for (i, e) in a.bezugspaare.iter().enumerate().rev() {
            ui.push_id(i, |ui| {
                ui.label(bold(format!("Nr. {} · {}", i + 1, e.beschreibung()), 13.));
                ui.collapsing(crate::sprache::t("Quellen und Revisionen"), |ui| {
                    let [l, r] = e.revisionen();
                    ui.label(txt(crate::sprache::satz!("Links · {l}\nRechts · {r}")));
                    ui.label(txt(e.nachweis()));
                });
                ui.horizontal_wrapped(|ui| {
                    if e.passt_zu(a, b) {
                        if ui
                            .add_enabled(
                                !self.offen_geaendert(),
                                Button::new(crate::sprache::t("Punkte laden")),
                            )
                            .on_disabled_hover_text(crate::sprache::t(
                                "Zuerst die Eingaben übernehmen oder zurücksetzen.",
                            ))
                            .clicked()
                        {
                            self.laden(a, b, i);
                        }
                    } else {
                        ui.label(txt("Anderes Vergleichsmodell"));
                    }
                    if e.ruecknehmbar()
                        && ui
                            .add_enabled(
                                !self.offen_geaendert(),
                                Button::new(crate::sprache::t("Dieses Maß zurücknehmen …")),
                            )
                            .on_disabled_hover_text(crate::sprache::t(
                                "Zuerst die Eingaben übernehmen oder zurücksetzen.",
                            ))
                            .clicked()
                    {
                        self.vorbereiten(abgleich::ruecknahme(a, b, i));
                    }
                });
                ui.separator();
            });
        }
    }

    fn abweichungen(&mut self, ui: &mut Ui, a: &Modell, b: &Modell, l: &mut Blatt, r: &mut Blatt) {
        let Some(p) = &self.pruefung else { return };
        ergebnis(ui, p);
        let v = &p.vergleich;
        ui.label(bold(
            crate::sprache::satz!(
                "{} ↔ {} · {} eindeutige Paare · {} links und {} rechts ungeklärt",
                v.ebenen[0],
                v.ebenen[1],
                v.paare.len(),
                v.links.len(),
                v.rechts.len()
            ),
            14.,
        ));
        ui.label(txt("Zuordnung über die Mitte im Grundriss und höchstens 15° Achsabweichung. Die Wand darf umgekehrt gezeichnet sein. Mehrdeutige Treffer bleiben offen."));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.suche)
                    .hint_text(crate::sprache::t("Kennung oder Öffnungsart"))
                    .desired_width(175.),
            );
            ui.checkbox(
                &mut self.konflikte,
                crate::sprache::t("Nur Abweichungen und Lücken"),
            );
        });
        let suche = self.suche.trim().to_lowercase();
        let trifft = |o: &Objekt| {
            suche.is_empty()
                || format!("{} {}", o.id, o.art)
                    .to_lowercase()
                    .contains(&suche)
        };
        let mut auswahl = None;
        ui.collapsing(
            crate::sprache::t("Grundrisse im Punktbezug überlagern"),
            |ui| {
                auswahl = deckung::zeichnen(ui, a, b, p, self.ziel.paar);
            },
        );
        let mut zeigen = false;
        let liste = |ui: &mut Ui,
                     auswahl: &mut Option<usize>,
                     zeigen: &mut bool,
                     l: &mut Blatt,
                     r: &mut Blatt| {
            let mut n = 0;
            ScrollArea::vertical()
                .id_salt("vergleich_paare")
                .max_height(235.)
                .show(ui, |ui| {
                    for (i, paar) in v.paare.iter().enumerate() {
                        if !trifft(&paar.links) && !trifft(&paar.rechts) {
                            continue;
                        }
                        let anders =
                            paar.links.art != paar.rechts.art || paar.links.art == "Öffnung";
                        let lage = paar.horizontal_m > p.eintrag.eingabe.grenze_m;
                        let k = p.merkmale[i].iter().filter(|v| v.konflikt).count()
                            + usize::from(anders)
                            + usize::from(lage);
                        let offen = p.merkmale[i].iter().filter(|v| v.delta.is_none()).count();
                        if self.konflikte && k + offen == 0 {
                            continue;
                        }
                        n += 1;
                        let titel = format!(
                            "{} ↔ {} · {k} Konflikte · {offen} offen",
                            paar.links.id, paar.rechts.id
                        );
                        if ui
                            .selectable_label(
                                self.ziel.paar == Some(i),
                                txt(titel).color(if k > 0 { WARNUNG } else { INK }),
                            )
                            .clicked()
                        {
                            *auswahl = Some(i);
                        }
                    }
                    for (k, seite) in [&v.links, &v.rechts].into_iter().enumerate() {
                        for q in seite.iter().filter(|q| trifft(&q.objekt)) {
                            n += 1;
                            let status = if q.kandidaten == 0 {
                                "kein Treffer"
                            } else {
                                "mehrdeutig"
                            };
                            if ui
                                .selectable_label(
                                    false,
                                    txt(format!(
                                        "{} · {} · {status}",
                                        if k == 0 { "Links" } else { "Rechts" },
                                        q.objekt.id
                                    ))
                                    .color(WARNUNG),
                                )
                                .clicked()
                            {
                                markieren(l, a, (k == 0).then_some(&q.objekt));
                                markieren(r, b, (k == 1).then_some(&q.objekt));
                                *zeigen = true;
                            }
                        }
                    }
                    if n == 0 {
                        ui.label(txt("Keine passenden Öffnungen gefunden."));
                    }
                });
        };
        liste(ui, &mut auswahl, &mut zeigen, l, r);
        if zeigen {
            self.offen = false;
            return;
        }
        if let Some(i) = auswahl.filter(|i| self.ziel.paar != Some(*i)) {
            if !self.ziel.beleg.trim().is_empty() {
                self.fehler = "Vor dem Fensterwechsel die laufende Korrektur übernehmen oder den Maßbeleg verwerfen.".into();
                return;
            }
            self.ziel = Auswahl {
                paar: Some(i),
                ..Default::default()
            };
            self.fehler.clear();
            markieren(l, a, Some(&v.paare[i].links));
            markieren(r, b, Some(&v.paare[i].rechts));
        }
        let Some(i) = self.ziel.paar else {
            ui.label(txt(
                "Wähle ein Paar für den Vergleich der einzelnen Eigenschaften.",
            ));
            return;
        };
        let paar = &v.paare[i];
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(
                format!(
                    "{} {} ↔ {} {}",
                    paar.links.art, paar.links.id, paar.rechts.art, paar.rechts.id
                ),
                15.,
            ));
            if ui
                .button(crate::sprache::t("In beiden Modellen zeigen"))
                .clicked()
            {
                markieren(l, a, Some(&paar.links));
                markieren(r, b, Some(&paar.rechts));
                self.offen = false;
            }
        });
        let lage = paar.horizontal_m > p.eintrag.eingabe.grenze_m;
        ui.label(
            txt(crate::sprache::satz!(
                "{} · Abstand der Mitten {:.1} mm{}",
                paar.befund,
                paar.horizontal_m * 1000.,
                if lage {
                    " · außerhalb der Prüfgrenze"
                } else {
                    ""
                }
            ))
            .color(if lage { WARNUNG } else { INK }),
        );
        ui.label(txt("Im linken Bezug · Differenz rechts minus links. Die Prüfgrenze vergleicht Modelle und bestätigt keine Messung."));
        ScrollArea::horizontal()
            .id_salt("vergleich_werte")
            .show(ui, |ui| {
                Grid::new("eigenschaften_paar")
                    .striped(true)
                    .spacing(vec2(14., 5.))
                    .show(ui, |ui| {
                        for s in ["Eigenschaft", "Links · m", "Rechts · m", "Δ mm", "Befund"] {
                            ui.label(bold(s, 12.));
                        }
                        ui.end_row();
                        for m in &p.merkmale[i] {
                            ui.label(txt(m.name).color(INK));
                            for v in m.werte {
                                ui.label(txt(
                                    v.map_or_else(|| "offen".into(), |x| format!("{x:.4}"))
                                ));
                            }
                            ui.label(txt(m
                                .delta
                                .map_or_else(|| "–".into(), |x| format!("{:+.1}", x * 1000.))));
                            let s = match m.werte {
                                [None, None] => "beide offen",
                                [None, _] => "links offen",
                                [_, None] => "rechts offen",
                                _ if m.konflikt => "Konflikt",
                                _ => "im Bereich",
                            };
                            ui.label(txt(s).color(if m.konflikt { WARNUNG } else { INK }));
                            ui.end_row();
                        }
                    });
            });
        for (k, o) in [&paar.links, &paar.rechts].into_iter().enumerate() {
            let text = if o.beleg.trim().is_empty() {
                "kein Beleg am Objekt"
            } else {
                &o.beleg
            };
            ui.label(txt(format!(
                "{} · {} · {}",
                if k == 0 { "Links" } else { "Rechts" },
                text,
                &p.eintrag.revisionen()[k][..12]
            )));
        }
        if p.sperre.is_some() {
            ui.label(txt("Dieser Vergleich ist nur zur Prüfung verfügbar.").color(WARNUNG));
            return;
        }
        if paar.links.art != "Fenster" || paar.rechts.art != "Fenster" {
            ui.label(
                txt("Für eine Maßkorrektur müssen beide Öffnungen als Fenster erfasst sein.")
                    .color(WARNUNG),
            );
            return;
        }
        ui.label(bold("Ein einzelnes Maß vorschlagen", 14.));
        let vorher = self.ziel.mass;
        ui.horizontal_wrapped(|ui| {
            for feld in [Mass::Breite,Mass::Hoehe,Mass::Bruestung] {
                if ui.add_enabled(feld.ziel(paar).is_some() && self.ziel.beleg.trim().is_empty(),SelectableLabel::new(self.ziel.mass==Some(feld),feld.name()))
                    .on_disabled_hover_text(crate::sprache::t("Fehlendes Maß oder laufender Vorschlag. Vor dem Wechsel den Maßbeleg verwerfen.")).clicked() {
                    self.ziel.mass = Some(feld);
                }
            }
        });
        if vorher != self.ziel.mass {
            self.ziel.bestaetigt = false;
            self.ziel.beleg.clear();
            self.fehler.clear();
        }
        let Some(feld) = self.ziel.mass else { return };
        if let Some([l, r]) = p.merkmale[i]
            .iter()
            .find(|m| m.mass == Some(feld))
            .and_then(|m| m.belege)
        {
            ui.label(txt(crate::sprache::satz!(
                "Messbuch links · {}     Rechts · {}",
                l.text(),
                r.text()
            )));
        }
        if let Err(s) = p.mass_pruefen(a, b, i, feld) {
            ui.label(txt(s).color(WARNUNG));
            if !self.ziel.beleg.is_empty()
                && ui.button(crate::sprache::t("Maßbeleg verwerfen")).clicked()
            {
                self.ziel = Auswahl {
                    paar: Some(i),
                    ..Default::default()
                };
            }
            return;
        }
        if let Some(wert) = feld.ziel(paar) {
            let info = if feld == Mass::Bruestung {
                " ab linkem Wandfuß"
            } else {
                ""
            };
            ui.label(
                bold(
                    crate::sprache::satz!("Vorschlag für {} · {:.4} m{info}", feld.name(), wert),
                    13.,
                )
                .color(TEAL),
            );
        }
        if !b.quellen.is_empty() && self.ziel.beleg.trim().is_empty() {
            ui.menu_button(crate::sprache::t("Fundstelle aus dem rechten Aufmaß"), |ui| {
                ui.set_width((ui.ctx().screen_rect().width()-110.).clamp(240.,520.));
                ui.label(txt("Zum Einfügen auswählen. Bildnummer oder Zeitpunkt für das Fenster im Beleg ergänzen."));
                ScrollArea::vertical().max_height(240.).show(ui,|ui| {
                    for (n,q) in b.quellen.iter().enumerate() {
                        if q.trim().is_empty() {continue;}
                        let name = q.rsplit_once(" · SHA256 ").map_or(q.as_str(),|(name,_)| name);
                        if ui.selectable_label(false,format!("{} · {name}",n+1)).on_hover_text(q).clicked() {
                            let quelle = q.split_once(" · SHA256 ").map_or_else(
                                || name.chars().take(360).collect::<String>(),
                                |(_,s)| format!("{name} · SHA256 {}",s.split_whitespace().next().unwrap_or_default()));
                            self.ziel.beleg = format!("Quelle {} · {quelle}",n+1);
                            self.ziel.bestaetigt = false;
                            ui.close_menu();
                        }
                    }
                });
            });
        }
        if ui
            .add(
                TextEdit::singleline(&mut self.ziel.beleg)
                    .desired_width(f32::INFINITY)
                    .char_limit(1024)
                    .hint_text(crate::sprache::t(
                        "Quelle und Fundstelle für dieses Maß, etwa Blatt, Bild oder Videozeit",
                    )),
            )
            .changed()
        {
            self.ziel.bestaetigt = false;
            self.fehler.clear();
        }
        ui.checkbox(
            &mut self.ziel.bestaetigt,
            crate::sprache::t(
                "Dasselbe Fenster und die unabhängige Herkunft des rechten Maßes habe ich geprüft.",
            ),
        );
        let mut pruefen = false;
        ui.horizontal_wrapped(|ui| {
            pruefen = ui.button(crate::sprache::t("Vorschau prüfen")).clicked();
            if ui.button(crate::sprache::t("Maßbeleg verwerfen")).clicked() {
                self.ziel.beleg.clear();
                self.ziel.bestaetigt = false;
                self.ziel.mass = None;
                self.fehler.clear();
            }
        });
        if pruefen {
            let schritt = p.vorschlag(a, b, i, feld, &self.ziel.beleg, self.ziel.bestaetigt);
            self.vorbereiten(schritt);
        }
    }
}

fn markieren(b: &mut Blatt, m: &Modell, o: Option<&Objekt>) {
    if let Some(o) = o {
        if let Some(w) = m
            .waende
            .get(o.wand)
            .filter(|w| w.oeffnungen.get(o.index).is_some_and(|v| v.id == o.id))
        {
            if b.ebene != w.ebene {
                b.ebene(w.ebene);
            }
            b.wahl(Some(o.wand), Some(o.index));
            return;
        }
    }
    b.wahl(None, None);
}

fn ergebnis(ui: &mut Ui, p: &Pruefung) {
    let fit = &p.einpassung;
    let e = &p.eintrag.eingabe;
    let ok = fit.eingehalten(e.grenze_m);
    ui.label(
        bold(
            crate::sprache::satz!(
                "{} · Prüfgrenze {:.1} mm",
                if ok {
                    "Punkte innerhalb der Grenze"
                } else {
                    "Punktabweichung zu groß"
                },
                1000. * e.grenze_m
            ),
            14.,
        )
        .color(if ok { TEAL } else { WARNUNG }),
    );
    ui.label(txt(crate::sprache::satz!(
        "Passpunkte · RMS {:.1} mm · maximal {:.1} mm     Kontrolle · maximal {:.1} mm",
        1000. * fit.rms_pass,
        1000. * fit.max_pass,
        1000. * fit.max_kontrolle
    )));
    let [x, y, z] = fit.versatz;
    ui.label(txt(crate::sprache::satz!("Rechts nach links · Drehung {:+.4}° · X {x:+.4} m · Y {y:+.4} m · Z {z:+.4} m · Faktoren links {:.7} und rechts {:.7}",
        fit.winkel.to_degrees(),fit.faktoren[0],fit.faktoren[1])));
    if let Some(s) = &p.sperre {
        ui.label(txt(s).color(WARNUNG));
    }
    ui.collapsing(crate::sprache::t("Punktabweichungen und Belege"), |ui| {
        ui.label(txt(&e.hoehenbeleg));
        for (punkt, [x, y, z]) in e.punkte.iter().zip(&fit.rest) {
            let d = x.hypot(*y).hypot(*z);
            ui.label(
                txt(crate::sprache::satz!(
                    "{} · {} · ΔX {:+.1} · ΔY {:+.1} · ΔZ {:+.1} · Betrag {:.1} mm · {}",
                    if punkt.kontrolle {
                        "Kontrolle"
                    } else {
                        "Passpunkt"
                    },
                    punkt.kennung,
                    1000. * x,
                    1000. * y,
                    1000. * z,
                    1000. * d,
                    punkt.beleg
                ))
                .color(if d > e.grenze_m { WARNUNG } else { INK }),
            );
        }
    });
}
