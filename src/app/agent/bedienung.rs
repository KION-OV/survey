use super::*;
use crate::atelier::{bildbezug::bildfolge, messbuch, sichtluecken::Status, zeichnung::Blatt};

/// Die sichtbare Auswahl und der Bezug zum Senden verwenden dieselbe Kennung.
/// Die lokale Messbilanz wird getrennt von der Frage aufgebaut.
pub(super) struct Bezug {
    pub id: Option<String>,
    pub titel: String,
    pub hinweis: String,
    pub frage: String,
    pub bilder: Vec<usize>,
}
impl Bezug {
    pub(super) fn neu(m: &Modell, b: &Blatt, alles: bool, ziel: Option<&str>) -> Self {
        let wahl = if let Some(id) = ziel {
            match vergleich::sprung(m, id, true) {
                Some(Entscheid::Teil { wand, oeffnung, .. }) => Some((&m.waende[wand], oeffnung)),
                _ => {
                    return Self {
                        id: Some(id.into()),
                        titel: format!("{id} · vorher"),
                        hinweis: "Im Vorschlag entfallen.".into(),
                        frage: "Prüfe, ob das entfallene Bauteil im Original noch erkennbar ist."
                            .into(),
                        bilder: vec![],
                    }
                }
            }
        } else if alles {
            None
        } else {
            b.objekt(m).map(|w| (w, b.loch))
        };
        if let Some((w, index)) = wahl {
            let o = index.and_then(|i| w.oeffnungen.get(i));
            let (id, art, offen) = match o {
                Some(o) => (&o.id, o.art.as_str(), kontrolle::feld_offen(o)),
                None => (&w.id, "Wand", kontrolle::wand_offen(m, w)),
            };
            let ebene = m
                .ebenen
                .get(w.ebene)
                .map_or("Geschoss offen", |e| e.name.as_str());
            let mut hinweise = Vec::new();
            if w.fixiert {
                hinweise.push("Fixiert".to_owned());
            }
            if !offen.is_empty() {
                hinweise.push(format!("Offen · {}", offen.join(", ")));
            }
            let sichtbar = m.luecke(&w.id).filter(|l| l.status(m) != Status::Geklaert);
            if let Some(l) = sichtbar {
                hinweise.push(format!("Nachaufnahme · {}", crate::ki::anzeigen(&l.blick)));
            }
            if let Some(f) = o.and_then(|o| m.fensterpruefung(&o.id)) {
                hinweise.push(if f.feld_veraendert(m, id) {
                    "Vom letzten Fensterbefund abweichend".into()
                } else {
                    format!("Fensterbefund · {}", f.befund)
                });
            }
            let quelle = o.map_or(&w.quelle, |o| &o.quelle);
            if quelle.trim().is_empty() {
                hinweise.push("Herkunft offen".into());
            }
            let frage = if w.fixiert {
                format!("Welche Belege weichen bei {id} von der fixierten Geometrie ab? Zeige die nötige Kontrolle, ohne etwas zu ändern.")
            } else if sichtbar.is_some() {
                format!("Von wo aus kann ich die verdeckte Stelle an {} aufnehmen, um {id} zu prüfen? Welche Kanten müssen sichtbar sein?",w.id)
            } else if !offen.is_empty() {
                format!("Wie kann ich bei {id} {} prüfen? Welche Ansicht oder Kontrollmessung fehlt noch?", offen.join(" und "))
            } else if o.is_some() {
                format!("Passen bei {id} beide Laibungen, Unterkante und Sturz zu den verfügbaren Aufnahmen? Zeige Abweichungen und unsichere Stellen.")
            } else {
                format!("Prüfe bei {id} die Anschlüsse und Öffnungen. Zeige mir mögliche Doppelungen und die noch fehlenden Belege.")
            };
            return Self {
                id: Some(id.clone()),
                titel: format!("{art} {id} · {ebene}"),
                hinweis: hinweise.join(" · "),
                frage,
                bilder: kontrolle::bilder(m, w, o),
            };
        }
        if !alles {
            if let Some(d) = b.detail.and_then(|k| m.ausbau.as_ref()?.details.get(k)) {
                return Self {
                    id: None,
                    titel: format!("Detail · {}", d.name),
                    hinweis: "Darstellungsdetail".into(),
                    frage:
                        "Welche Perspektive zeigt die Lage dieses Details zum zugehörigen Bauteil?"
                            .into(),
                    bilder: vec![],
                };
            }
        }
        let titel = if alles {
            "Gesamtes Modell".into()
        } else {
            m.ebenen
                .get(b.ebene)
                .map_or_else(|| "Projekt".into(), |e| e.name.clone())
        };
        let waende = m
            .waende
            .iter()
            .filter(|w| alles || w.ebene == b.ebene)
            .count();
        let anzahl = m
            .waende
            .iter()
            .filter(|w| alles || w.ebene == b.ebene)
            .map(|w| w.oeffnungen.len())
            .sum::<usize>();
        let hinweis = if m.waende.is_empty() {
            String::new()
        } else {
            format!(
                "{} · {}",
                crate::app::bauteilzahl(waende, anzahl),
                if m.einheit == "m" {
                    "Maße in m"
                } else {
                    "Maßstab offen"
                }
            )
        };
        let frage = if m.waende.is_empty() {
            "Erstelle aus den ausgewählten Aufnahmen einen bearbeitbaren Entwurf. Zeige unsichere Kanten und lass fehlende Maße offen.".into()
        } else if m.einheit != "m" {
            "Welche sichtbare Strecke eignet sich als Maßstabsbezug? Wo kann ich unabhängig kontrollieren?".into()
        } else {
            "Welche Wände und Öffnungen brauchen noch Belege? Zeige den wichtigsten Widerspruch und die passende Nachaufnahme.".into()
        };
        Self {
            id: None,
            titel,
            hinweis,
            frage,
            bilder: vec![],
        }
    }

    pub(super) fn kontext(&self, ui: &mut Ui, m: &Modell) {
        ui.label(bold(&self.titel, 14.).color(TEAL));
        if !self.hinweis.is_empty() {
            ui.label(txt(&self.hinweis));
        }
        if !self.bilder.is_empty() {
            ui.label(txt(crate::sprache::satz!(
                "Bildverweise · {}",
                nummern(&self.bilder)
            )));
        }
        ui.collapsing(crate::sprache::t("Messstatus · lokal"), |ui| {
            if let Some(id) = &self.id {
                let index = messbuch::Index::neu(m);
                for ziel in index
                    .ziele()
                    .into_iter()
                    .filter(|z| z.objekt() == Some(id.as_str()))
                {
                    if let Some(p) = index.ergebnis(&ziel) {
                        ui.label(bold(ziel.titel(), 12.5));
                        for (name, status) in ziel.namen().iter().zip(p.status) {
                            ui.label(txt(format!("{name} · {}", status.text())))
                                .on_hover_text(status.schritt());
                        }
                    }
                }
            }
            ui.label(txt(messbuch::kurz(m)));
            ui.label(txt("Messbuch, Bezugspaare und Messimporte bleiben hier."));
        });
    }
}
fn nummern(n: &[usize]) -> String {
    n.iter()
        .map(|k| format!("#{k}"))
        .collect::<Vec<_>>()
        .join(", ")
}

impl Agent {
    pub(super) fn menue(
        &mut self,
        ui: &mut Ui,
        ki: &Verbindung,
        einrichten: &mut bool,
        edit: bool,
    ) {
        let busy = self.job.is_some();
        let (status, farbe) = if busy {
            ("●  Auftrag läuft", TEAL)
        } else if self.folge.is_some() {
            ("●  Nachprüfung bereit", WARNUNG)
        } else if self.vorschlag.is_some() {
            ("●  Vorschlag wartet", WARNUNG)
        } else if !self.fehler.is_empty() {
            ("●  Auftrag prüfen", RED)
        } else if !ki.aktiv() {
            ("Manuell", SUB)
        } else if !self.quellen.is_empty() {
            ("●  Quellen gewählt", TEAL)
        } else {
            ("Bereit", SUB)
        };
        ui.horizontal(|ui| {
            ui.label(bold(status, 13.).color(farbe));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ComboBox::from_id_salt("agent-denkstufe")
                    .width(94.)
                    .height(450.)
                    .selected_text(ki.anbieter.titel())
                    .show_ui(ui, |ui| {
                        ui.set_max_width(235.);
                        ui.label(bold(ki.name(), 13.));
                        if ki.aktiv() && !ki.ist_chatgpt() {
                            ui.label(txt(ki.empfaenger()));
                        }
                        if ki.ist_chatgpt() {
                            ui.label(txt("Denkstufe"));
                            for stufe in agentenlauf::Denkstufe::ALLE {
                                if ui
                                    .add_enabled(
                                        !busy,
                                        Button::new(stufe.titel())
                                            .selected(self.denkstufe == stufe),
                                    )
                                    .clicked()
                                {
                                    self.denkstufe = stufe;
                                    if let Err(e) = self.stufe_speichern() {
                                        self.fehler = e;
                                    }
                                    ui.close_menu();
                                }
                            }
                            ui.label(txt(
                                "Höhere Stufen können mehr Zeit und Kontingent benötigen.",
                            ));
                        }
                        ui.separator();
                        for (seite, label, aktiv) in [
                            (Bereich::Quellen, "Quellen und Video", edit),
                            (
                                Bereich::Werkzeuge,
                                "Bildprüfung und Begehung",
                                edit && ki.bilder() && self.folge.is_none(),
                            ),
                            (
                                Bereich::Ort,
                                "Adresse und Internet",
                                edit && self.folge.is_none(),
                            ),
                            (Bereich::Verlauf, "Gespräch und letzter Entwurf", true),
                        ] {
                            if ui
                                .add_enabled(aktiv && !busy, Button::new(label).frame(false))
                                .clicked()
                            {
                                self.bereich = seite;
                                self.neu = true;
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui
                            .add_enabled(!busy, Button::new(crate::sprache::t("KI einrichten …")))
                            .clicked()
                        {
                            *einrichten = true;
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                !busy && self.vorschlag.is_none(),
                                Button::new(crate::sprache::t("Gespräch leeren")),
                            )
                            .clicked()
                        {
                            self.nachrichten.clear();
                            self.korrektur = None;
                            self.begehungsbezug.clear();
                            self.fehler.clear();
                            self.anhaenge_loesen();
                            self.bereich = Bereich::Dialog;
                            ui.close_menu();
                        }
                    })
                    .response
                    .on_hover_text(crate::sprache::satz!(
                        "{} · Modell, Werkzeuge, Internet und Verlauf",
                        ki.empfaenger()
                    ));
            });
        });
        ui.separator();
    }

    pub(super) fn vorlage(&mut self, text: &str) {
        if self.text.starts_with('/') || self.text.trim().is_empty() {
            self.text.clear();
        }
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
        self.text.push_str(text);
        self.fokus = true;
        self.bereich = Bereich::Dialog;
    }

    pub(super) fn quellenstatus(&self, ki: &Verbindung) -> String {
        if !self.mit_quellen() {
            return if ki.bilder() && !self.ohne_bilder {
                "Nur 3D-Ansichten · ohne Web".into()
            } else {
                "Ohne Anhänge · ohne Web".into()
            };
        }
        let film = self.quellen.iter().any(|p| agentenlauf::video(p));
        let exakt = !self.belegnummern.trim().is_empty();
        let mut info = if exakt {
            match agentenlauf::belegnummern(&self.belegnummern) {
                Ok(n) => format!("{} Bildnummern", n.len()),
                Err(_) => "Bildnummern prüfen".into(),
            }
        } else if film && self.folge.is_none() && self.video == Videoweg::Original {
            "Originalfilm + Ton".into()
        } else if film && self.folge.is_none() && self.video == Videoweg::Leser {
            "Videoleser".into()
        } else if self.quellen.is_empty() {
            "Ohne Anhänge".into()
        } else {
            format!(
                "{} {}",
                self.quellen.len(),
                if self.quellen.len() == 1 {
                    "Datei"
                } else {
                    "Dateien"
                }
            )
        };
        if film
            && self.folge.is_none()
            && ki.ton()
            && !self.ton_aus
            && !exakt
            && self.video != Videoweg::Original
        {
            info.push_str(" + Ton");
        }
        if self.folge.is_none() && self.begehung {
            info.push_str(" · Begehung");
        } else {
            if self.folge.is_none() && !self.ohne_web {
                info.push_str(if ki.ist_chatgpt() {
                    " · Web"
                } else {
                    " · Karten"
                });
            }
            if self.folge.is_none() && self.bildabgleich {
                info.push_str(" · Bildabgleich");
            } else if self.folge.is_none() && self.bildlupe {
                info.push_str(" · Lupe");
            }
            if ki.bilder() && !self.ohne_bilder {
                info.push_str(" · 3D");
            }
        }
        info
    }

    /// Die Dateisuche ist auf die tatsächlich angehakten Nummern beschränkt.
    /// So blockiert ein fehlendes Original eines anderen Bauteils die Prüfung nicht.
    pub(super) fn nummern_anhaengen(
        &mut self,
        belege: &super::super::belege::Vergleich,
        m: &Modell,
        stand: Option<&Path>,
        nr: &[usize],
    ) -> Result<(), String> {
        let bilder = bildfolge(&m.quellen);
        let text = nummern(nr);
        if agentenlauf::belegnummern(&text)?.is_empty() {
            return Err("Zuerst Bildnummern auswählen.".into());
        }
        let mut auszug = Modell::default();
        for &n in nr {
            let b = bilder
                .get(n - 1)
                .ok_or_else(|| format!("Bild #{n} fehlt im aktuellen Entwurf."))?;
            auszug
                .quellen
                .push(format!("{} · SHA256 {}", b.name, b.sha));
        }
        let dateien = belege.anhaenge(&auszug, stand)?;
        self.anhaenge_loesen();
        self.anhaengen(&dateien)?;
        self.belegnummern = text;
        if let Some(f) = &mut self.folge {
            f.mit_quellen = true;
        }
        Ok(())
    }

    pub(super) fn quellenwahl(
        &mut self,
        ui: &mut Ui,
        ki: &Verbindung,
        m: &Modell,
        bezug: &Bezug,
        belege: &super::super::belege::Vergleich,
        stand: Option<&Path>,
    ) -> Option<usize> {
        let mut ansehen = None;
        let bilder = bildfolge(&m.quellen);
        ui.label(txt(crate::sprache::satz!(
            "{} · {} registrierte Quellen · {} Bilder",
            ki.anbieter.titel(),
            m.quellzahl(),
            bilder.len()
        )));
        ui.label(txt("Erst Senden übermittelt Modellkontext, Gespräch und gewählte Medien. Messbuch, Messimporte und Bezugspaare bleiben lokal."));
        if !ki.bilder() {
            ui.label(txt("Nur Text · für Aufnahmen ein Bildmodell wählen.").color(WARNUNG));
        }
        if ki.bilder() && !bezug.bilder.is_empty() {
            ui.label(bold(
                crate::sprache::satz!("Verweise · {}", bezug.titel),
                13.,
            ));
            ui.label(txt(nummern(&bezug.bilder)));
            if ui
                .button(crate::sprache::t("Nur diese Belege anhängen"))
                .on_hover_text(crate::sprache::t(
                    "Ersetzt die Auswahl nach der Prüfung aller benötigten Originale.",
                ))
                .clicked()
            {
                if let Err(e) = self.nummern_anhaengen(belege, m, stand, &bezug.bilder) {
                    self.fehler = e;
                }
            }
        }
        if !bilder.is_empty() {
            ui.separator();
            ui.label(bold("Registrierte Bilder", 13.));
            ui.label(txt("Ansehen öffnet nur das Original. Häkchen bestimmen die Bildauswahl für den Auftrag."));
            let mut nr = agentenlauf::belegnummern(&self.belegnummern).unwrap_or_default();
            const N: usize = 6;
            let seiten = bilder.len().div_ceil(N);
            self.quellseite = self.quellseite.min(seiten - 1);
            if seiten > 1 {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(self.quellseite > 0, Button::new("‹"))
                        .clicked()
                    {
                        self.quellseite -= 1;
                    }
                    ui.label(txt(format!("{} / {}", self.quellseite + 1, seiten)));
                    if ui
                        .add_enabled(self.quellseite + 1 < seiten, Button::new("›"))
                        .clicked()
                    {
                        self.quellseite += 1;
                    }
                });
            }
            for (i, b) in bilder.iter().enumerate().skip(self.quellseite * N).take(N) {
                let n = i + 1;
                ui.horizontal(|ui| {
                    let mut drin = nr.contains(&n);
                    if ui
                        .add_enabled(ki.bilder(), Checkbox::new(&mut drin, format!("#{n}")))
                        .changed()
                    {
                        if drin {
                            nr.push(n);
                        } else {
                            nr.retain(|k| *k != n);
                        }
                        if nr.len() > agentenlauf::MAX_BILDER {
                            nr.pop();
                            self.fehler = "Höchstens 48 Bilder auswählen.".into();
                        } else {
                            self.belegnummern = nummern(&nr);
                            if nr.is_empty() {
                                self.anhaenge_loesen();
                            }
                        }
                    }
                    if ui.small_button(crate::sprache::t("Ansehen")).clicked() {
                        ansehen = Some(n);
                    }
                    let label = format!("{} {}", b.zeit.as_deref().unwrap_or(""), b.name);
                    ui.add(Label::new(txt(&label)).truncate())
                        .on_hover_text(label);
                });
            }
            if ki.bilder() && !nr.is_empty() {
                let fehlt = nr
                    .iter()
                    .copied()
                    .filter(|k| {
                        bilder.get(k - 1).is_none_or(|b| {
                            !self
                                .quellen
                                .iter()
                                .any(|p| p.file_name().is_some_and(|s| s == b.name.as_str()))
                        })
                    })
                    .collect::<Vec<_>>();
                if !fehlt.is_empty() {
                    ui.label(
                        txt(crate::sprache::satz!(
                            "Originale noch nicht angehängt · {}",
                            nummern(&fehlt)
                        ))
                        .color(WARNUNG),
                    );
                }
                if ui
                    .button(crate::sprache::t("Auswahl prüfen und anhängen"))
                    .clicked()
                {
                    if let Err(e) = self.nummern_anhaengen(belege, m, stand, &nr) {
                        self.fehler = e;
                    }
                }
            }
            if ki.bilder()
                && self.quellen.is_empty()
                && nr.is_empty()
                && ui
                    .button(crate::sprache::t("Alle Originale anhängen"))
                    .clicked()
            {
                self.originale(belege, m, stand);
            }
            ui.separator();
        }
        self.dateien(ui, m, ki);
        ansehen
    }
}

pub(super) fn ort(
    ui: &mut Ui,
    a: &mut Agent,
    m: &Modell,
    ki: &Verbindung,
) -> (Option<String>, Option<String>) {
    let (mut adresse_merken, mut kartenabruf) = (None, None);
    let aktuell = a
        .vorschlag
        .as_ref()
        .filter(|v| v.alt == *m)
        .map_or(m, |v| &v.neu);
    let mut online = !a.ohne_web;
    if a.begehung {
        online = false;
    }
    if ui.add_enabled(!a.begehung,Checkbox::new(&mut online,if ki.ist_chatgpt(){"Internet"}else{"Kartendienste"})).on_hover_text(if ki.ist_chatgpt(){crate::sprache::t("Erlaubt Websuche und den Abruf öffentlicher Kartendaten für die Adresse.")}else{crate::sprache::t("Adress- und Kartenabruf bei öffentlichen Geodiensten. Das Modell hat keinen Webzugriff.")}).changed(){a.ohne_web=!online;}
    ui.label(txt("Eine neue Adresse kannst du lokal speichern. Beim Kartenabruf gehen Adresse und Koordinaten an öffentliche Geodienste."));
    let mut adresse = a.adresse.clone().unwrap_or_else(|| aktuell.adresse.clone());
    let feld = ui.add(
        TextEdit::singleline(&mut adresse)
            .hint_text(crate::sprache::t("Straße Hausnummer, Ort"))
            .desired_width(ui.available_width())
            .char_limit(240),
    );
    if std::mem::take(&mut a.ort_fokus) {
        feld.request_focus();
        feld.scroll_to_me(Some(Align::Center));
    }
    if feld.changed() {
        a.adresse = Some(adresse.clone());
    }
    if a.vorschlag.is_none() && adresse.trim() != aktuell.adresse && a.adresse.is_some() {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if adresse.trim().is_empty() {
                    crate::sprache::t("Adresse lösen")
                } else {
                    crate::sprache::t("Adresse übernehmen")
                })
                .on_hover_text(crate::sprache::t(
                    "Ändert die Projektadresse lokal. Der bisherige Kartenbezug wird gelöst.",
                ))
                .clicked()
            {
                adresse_merken = Some(adresse.trim().to_owned());
            }
            if ui.small_button(crate::sprache::t("Zurück")).clicked() {
                a.adresse = None;
            }
        });
    }
    if !adresse.is_empty() && !a.ohne_web && !a.begehung {
        ui.collapsing(crate::sprache::t("Karten und Höhen"),|ui|{
                    ui.label(txt("SURVEY fragt die Adresse beim Südtiroler Geodienst ab. Bei einem eindeutigen Treffer lädt es den Kartenausschnitt von OpenStreetMap oder OpenFreeMap. Für den Berghorizont gehen die geographischen Koordinaten an PVGIS. Gespeicherte Daten kannst du offline ansehen."));
                    ui.checkbox(&mut a.neu_abrufen,crate::sprache::t("Beim Senden neu abrufen"));
                    if a.vorschlag.is_none() && ui.button(crate::sprache::t("Karten abrufen · ohne KI")).clicked(){kartenabruf=Some(adresse.clone());}
                    if let Some(ort)=aktuell.ort.as_ref().filter(|o|o["adresse"].as_str()==Some(adresse.as_str())){
                        ui.label(txt(crate::sprache::satz!("{} Gebäudeumrisse",ort["gebaeude"].as_array().map_or(0,Vec::len))));
                        if let Some(q)=ort["weitere_adresspunkte"].as_array().filter(|v|!v.is_empty()){
                            ui.label(txt(crate::sprache::satz!("Weitere Adresspunkte · {}",q.iter().filter_map(|p|p["nummer"].as_str()).collect::<Vec<_>>().join(", "))));
                        }
                        if let Some(d)=ort["hoehen"]["datensatz"].as_str(){ui.label(txt(crate::sprache::satz!("Höhenraster · {d}")));}
                        ui.hyperlink_to(crate::sprache::t("© OpenStreetMap-Mitwirkende"),"https://www.openstreetmap.org/copyright");
                        ui.hyperlink_to(crate::sprache::t("EU-Kommission · PVGIS"),"https://joint-research-centre.ec.europa.eu/photovoltaic-geographical-information-system-pvgis_en");
                        ui.hyperlink_to(crate::sprache::t("Gemeindenverband und Land Südtirol"),"https://natur-raum.provinz.bz.it/de/geodienste-nutzen");
                    }
                });
    }
    (adresse_merken, kartenabruf)
}

pub(super) fn werkzeuge(
    ui: &mut Ui,
    a: &mut Agent,
    m: &Modell,
    ki: &Verbindung,
    belege: &super::super::belege::Vergleich,
    stand: Option<&Path>,
) -> bool {
    let mut rundgang = false;
    {
        let aktuell = m;
        ui.horizontal_wrapped(|ui|{
                if ki.bilder(){
                ui.add_enabled(!a.begehung,Checkbox::new(&mut a.bildabgleich,"Bildabgleich")).on_hover_text(crate::sprache::t("Der KI-Agent sucht Passpunkte, berechnet den Kamerastand und prüft projizierte Kanten. Für Korrekturen sind mehrere Blickwinkel erforderlich."));
                ui.add_enabled(!a.bildabgleich&&!a.begehung,Checkbox::new(&mut a.bildlupe,"Bildlupe")).on_hover_text(crate::sprache::t("Ein zusätzlicher Prüfdurchgang wählt bis zu 16 Ausschnitte aus den angehängten Bildern. Danach prüft der Agent die Details in Farbe und mit verstärktem Kontrast."));
                let mut bilder=!a.ohne_bilder;
                if ui.add_enabled(!a.begehung,Checkbox::new(&mut bilder,"3D prüfen")).on_hover_text(crate::sprache::t("Drei Modellansichten und bis zu sechs Überlagerungen mit den Originalen. Bei versetzten Gebäudeteilen zusätzlich zwei frontale Ansichten.")).changed(){a.ohne_bilder=!bilder;}
                }
            });
        if a.bildabgleich {
            let wiederholbar = aktuell.kameralaeufe.last().is_some_and(|s| {
                s.basis == s.stand
                    && agentenlauf::belegnummern(&a.belegnummern)
                        .is_ok_and(|nr| nr.iter().copied().eq(s.bilder.iter().map(|b| b.bild)))
            });
            if !wiederholbar {
                a.bildpunkte_behalten = false;
            }
            if wiederholbar {
                ui.checkbox(&mut a.bildpunkte_behalten,crate::sprache::t("Gespeicherte Bildmarken verwenden"))
                        .on_hover_text(crate::sprache::t("Kameras und Bildspuren neu berechnen. Der KI-Agent prüft Originale und Überlagerungen, ohne vorher die Bauteile neu zuzuordnen."));
            }
        } else {
            a.bildpunkte_behalten = false;
        }
    }
    ui.label(txt("Bildabgleich, Lupe und 3D-Prüfung können mehrere Modellaufrufe mit den ausgewählten Belegen auslösen. Die lokale Prüfung läuft unabhängig davon."));
    ui.separator();
    if let Some((s, lauf)) = m
        .kameralaeufe
        .last()
        .and_then(|s| Some((s, m.protokoll.iter().rev().find(|l| l.id == s.lauf)?)))
    {
        if !s.bilder.is_empty()
            && ui
                .button(crate::sprache::t("Mit denselben Bildern vorbereiten"))
                .clicked()
        {
            let nr = s.bilder.iter().map(|b| b.bild).collect::<Vec<_>>();
            match a.nummern_anhaengen(belege, m, stand, &nr) {
                Err(e) => a.fehler = e,
                Ok(()) => {
                    a.bildabgleich = true;
                    a.ohne_bilder = false;
                    a.alle = true;
                    a.vorlage(&crate::ki::anzeigen(&lauf.auftrag));
                }
            }
        }
    }
    if (!m.quellen.is_empty() || !a.quellen.is_empty())
        && ui
            .button(crate::sprache::t("Bildabgleich vorbereiten"))
            .clicked()
        && a.originale(belege, m, stand)
    {
        a.begehung = false;
        a.video = Videoweg::Bildfolge;
        a.bildabgleich = true;
        a.ohne_bilder = false;
        a.vorlage("Vergleiche das Modell räumlich mit den Aufnahmen. Prüfe besonders die Brüstungen und schlage nur durch mehrere Bilder gestützte Korrekturen vor.");
    }
    if ui.button(crate::sprache::t("3D-Prüfung vorbereiten")).on_hover_text(crate::sprache::t("Verwendet angehängte Quellen oder sucht die registrierten Originale. Du kannst vor dem Senden auswählen.")).clicked()
        && (m.quellen.is_empty() || a.originale(belege,m,stand)) {
        a.ohne_bilder=false;
        a.begehung=false;
        a.bildabgleich=false;
        a.vorlage("Vergleiche die aktuellen 3D-Ansichten mit den verfügbaren Belegen. Korrigiere erkennbare räumliche Fehler und zeige die verbleibenden Unsicherheiten.");
    }
    if let Some(b) = m.begehungen.last() {
        if ui
            .button(bold("Begehung öffnen", 14.).color(TEAL))
            .clicked()
        {
            rundgang = true;
        }
        ui.label(txt(b.titel()));
    }
    if (!m.quellen.is_empty() || !a.quellen.is_empty())
        && ui
            .button(crate::sprache::t("Stiegenhäuser prüfen …"))
            .clicked()
        && a.originale(belege, m, stand)
    {
        a.begehung = true;
        a.bildabgleich = false;
        a.bildlupe = false;
        a.vorlage("Wo liegen die Stiegenhäuser? Ordne die erkennbaren Zugänge den gezeichneten Treppen, Wänden und Öffnungen zu. Prüfe Podeste, Geschossversatz und Tonhinweise. Zeige Belege, Alternativen und notwendige Nachaufnahmen.");
    }
    rundgang
}

pub(super) fn verlauf(ui: &mut Ui, a: &Agent, m: &Modell, notiz: &str) {
    if !m.lauf.is_empty() {
        ui.add_space(6.);
        ui.label(bold("Letzter Entwurf", 13.));
        if let Some(l) = m.protokoll.last() {
            if let Some(r) = l.aufrufe.last() {
                ui.label(txt(format!(
                    "{} · {} · {:.0} s",
                    r.anzeige(),
                    if l.aufrufe.len() == 1 {
                        "1 Aufruf".to_string()
                    } else {
                        format!("{} Aufrufe", l.aufrufe.len())
                    },
                    l.aufrufe
                        .iter()
                        .map(|q| q.dauer_ms as f64 / 1000.)
                        .sum::<f64>()
                )))
                .on_hover_text(
                    l.aufrufe
                        .iter()
                        .map(|r| {
                            format!(
                                "{} · {} · {}",
                                crate::ki::anzeigen(&r.schritt),
                                r.anzeige(),
                                crate::ki::anzeigen(&r.id)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
        }
        let inhalt = m
            .begehungen
            .last()
            .filter(|b| {
                b.lauf == m.lauf
                    && !b
                        .ergebnis
                        .offen
                        .iter()
                        .any(|v| v.starts_with("Quelle oder Zeitabschnitt"))
            })
            .map(|b| b.ergebnis.befund.as_str())
            .unwrap_or_else(|| m.protokoll.last().map_or(notiz, |p| p.antwort.as_str()));
        ui.label(crate::ki::anzeigen(inhalt));
        ui.label(txt(crate::app::bauteilzahl(
            m.waende.len(),
            m.waende.iter().map(|w| w.oeffnungen.len()).sum(),
        )));
    } else if a.nachrichten.is_empty() {
        ui.label(txt("Noch kein Gespräch in diesem Aufmaß."));
    }
    for [frage, antwort] in &a.nachrichten {
        ui.separator();
        ui.label(bold(crate::ki::anzeigen(frage), 13.));
        ui.label(crate::ki::anzeigen(antwort));
    }
}

impl Agent {
    pub(super) fn eingabe(
        &mut self,
        ui: &mut Ui,
        ki: &Verbindung,
        bezug: &Bezug,
        edit: bool,
        tastatur: bool,
    ) -> bool {
        let busy = self.job.is_some();
        let folge = self.folge.is_some();
        ui.separator();
        ui.horizontal(|ui|{
            ui.label(txt("Bezug"));
            let breite=if folge{ui.available_width()}else{ui.available_width()-66.};
            ui.add_sized([breite.max(48.),22.],Label::new(bold(&bezug.titel,12.5).color(TEAL)).truncate())
                .on_hover_text(&bezug.titel);
            if !folge {
                if ui.add_enabled(!busy,Button::new(crate::sprache::t("Alles")).selected(self.alle))
                    .on_hover_text(crate::sprache::t("Den ganzen Entwurf als Bezug wählen. Die Auswahl ist der Arbeitsauftrag, der Modellkontext bleibt erhalten."))
                    .clicked() { self.alle = !self.alle; }
            }
        });
        if edit {
            ui.horizontal(|ui|{
                if ui.add_enabled(!busy, Button::new(txt("Quellen …").color(TEAL))).clicked(){
                    self.bereich=if self.bereich==Bereich::Quellen{Bereich::Dialog}else{Bereich::Quellen};
                    self.neu=true;
                }
                let status=self.quellenstatus(ki);
                ui.add(Label::new(txt(&status).color(if self.quellen.is_empty(){SUB}else{INK})).truncate())
                    .on_hover_text(crate::sprache::satz!("{status}\n{} erhält Auftrag, Modellkontext, Verlauf und gewählte Belege. Ein Direktvideo enthält die ganze Aufnahme mit Ton.",ki.empfaenger()));
            });
        }
        let id = ui.id().with("frage");
        let neuer_fokus =
            !busy && self.bereich == Bereich::Dialog && std::mem::take(&mut self.fokus);
        if neuer_fokus {
            ui.memory_mut(|s| s.request_focus(id));
        }
        let offen = self.bereich == Bereich::Dialog;
        let bereit = offen && !busy && !self.text.trim().is_empty() && !self.text.starts_with('/');
        let enter = bereit
            && !folge
            && !neuer_fokus
            && tastatur
            && ui.memory(|m| m.has_focus(id))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        ui.add_sized(
            [ui.available_width(), 45.],
            TextEdit::multiline(&mut self.text)
                .id(id)
                .char_limit(12000)
                .interactive(!busy)
                .hint_text(if folge {
                    crate::sprache::t("Prüffrage anpassen")
                } else {
                    crate::sprache::t("Was soll sich ändern?   „/“ für Vorschläge")
                })
                .desired_rows(2),
        );
        let mut senden = enter;
        ui.horizontal(|ui| {
            ui.add_sized(
                [
                    (ui.available_width() - if folge { 135. } else { 90. }).max(48.),
                    30.,
                ],
                Label::new(txt(format!("An {}", ki.anbieter.titel()))).truncate(),
            )
            .on_hover_text(ki.empfaenger());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !offen && !busy {
                    if ui.button(crate::sprache::t("Zum Auftrag")).clicked() {
                        self.bereich = Bereich::Dialog;
                        self.fokus = true;
                        self.neu = true;
                    }
                } else {
                    senden |= ui
                        .add_enabled(
                            bereit,
                            Button::new(
                                bold(
                                    if folge {
                                        crate::sprache::t("Prüfung senden")
                                    } else {
                                        crate::sprache::t("Senden")
                                    },
                                    13.,
                                )
                                .color(WHITE),
                            )
                            .fill(INK)
                            .min_size(vec2(82., 31.)),
                        )
                        .on_hover_text(crate::sprache::satz!("Senden an {}", ki.empfaenger()))
                        .clicked();
                }
            });
        });
        senden
    }
}
