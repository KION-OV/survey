use super::*;
use crate::atelier::anbau::{abstand, deckung, Anbau};
use crate::atelier::staffel::{Auswahl, Trennung};
use crate::atelier::Punkt;

#[derive(Default)]
pub(super) struct Editor {
    basis: Option<Modell>,
    alt: Option<String>,
    eingabe: Auswahl,
    neu: Option<Anbau>,
    pub vorschau: Option<Modell>,
    fehler: String,
    filter: String,
}
fn punkte(ui: &mut Ui, kontur: &mut Vec<Punkt>, achsen: bool) {
    let mut neu = None;
    let mut weg = None;
    let len = kontur.len();
    for (i, p) in kontur.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(format!("{i}")));
            for (j, f) in p.iter_mut().enumerate() {
                ui.add(
                    DragValue::new(f)
                        .speed(0.005)
                        .prefix(if j == 0 { "X " } else { "Y " })
                        .max_decimals(4),
                );
            }
            if achsen {
                if ui
                    .small_button("+")
                    .on_hover_text(crate::sprache::t("Kante hier teilen"))
                    .clicked()
                {
                    neu = Some(i)
                }
                if len > 3
                    && ui
                        .small_button("−")
                        .on_hover_text(crate::sprache::t("Ecke entfernen"))
                        .clicked()
                {
                    weg = Some(i)
                }
            }
        });
    }
    if let Some(i) = neu {
        kontur.insert(
            i + 1,
            crate::atelier::mix(kontur[i], kontur[(i + 1) % len], 0.5),
        );
    } else if let Some(i) = weg {
        kontur.remove(i);
    }
}

fn anbau_eingabe(ui: &mut Ui, v: &mut Anbau, m: &Modell, b: &mut Blatt) {
    ui.label(txt("Eine Kartenkontur als bearbeitbaren Anbau vorschlagen. Lage und Fußbodenhöhen bleiben Annahmen bis zur Maßkontrolle."));
    let alt = v.gebaeude.clone();
    ComboBox::from_id_salt("anbau_umriss")
        .selected_text(if alt.is_empty() {
            crate::sprache::t("Umriss wählen")
        } else {
            &alt
        })
        .width(ui.available_width() - 12.)
        .show_ui(ui, |ui| {
            for (i, g) in m.gebaeude().iter().enumerate() {
                let Some(id) = g["id"].as_str() else { continue };
                if m.lage.as_ref().is_some_and(|l| l.id == id)
                    || m.staffeln.iter().any(|s| s.gebaeude == id)
                {
                    continue;
                }
                ui.selectable_value(
                    &mut v.gebaeude,
                    id.to_owned(),
                    format!("Nr. {} · {} m² · {id}", i + 1, g["flaeche_m2"]),
                );
            }
        });
    if alt != v.gebaeude {
        v.umriss.clear();
        v.fugen.clear();
    }
    if v.gebaeude.is_empty() {
        return;
    }
    if v.umriss.is_empty() {
        match v.kontur(m) {
            Ok(r) => v.umriss = r,
            Err(e) => {
                ui.label(txt(e).color(WARNUNG));
                return;
            }
        }
    }
    ui.add(
        TextEdit::singleline(&mut v.prefix)
            .hint_text(crate::sprache::t("Kürzel der neuen Wandkennungen")),
    );
    ui.label(bold("Geschosse des Anbaus", 13.));
    for (k, e) in m.ebenen.iter().enumerate().filter(|(_, e)| e.z.is_some()) {
        eintrag(ui, &mut v.geschosse, k, &e.name);
    }
    ui.collapsing(crate::sprache::t("Plattenkontur und Wandachsen"),|ui|{
        ui.label(txt("Ecken vor der Übernahme anpassen. Auf allen gewählten Geschossen wird dieselbe Kontur verwendet."));
        if ui.button(crate::sprache::t("Kartenkontur wiederherstellen")).clicked(){
            let mut original=v.clone();original.umriss.clear();
            if let Ok(r)=original.kontur(m){v.umriss=r;v.fugen.clear()}
        }
        punkte(ui,&mut v.umriss,true);
        if ui.button(crate::sprache::t("Bestandsecken im Grundriss")).clicked(){b.ansicht(Sicht::Grundriss);b.ecken=true;}
    });
    let mut moeglich = vec![];
    for &k in &v.geschosse {
        let e = &m.ebenen[k];
        if let Some(d) = abstand(&v.umriss, &e.kontur) {
            ui.label(txt(crate::sprache::satz!(
                "{} · Abstand zur Hauptkontur {d:.3} {}",
                e.name,
                m.einheit
            )));
        }
        for (i, (&x, &y)) in v
            .umriss
            .iter()
            .zip(v.umriss.iter().cycle().skip(1))
            .enumerate()
        {
            let (gedeckt, frei) = deckung(m, k, x, y);
            if gedeckt > 1e-6 && frei < 1e-6 {
                moeglich.push([k, i]);
                eintrag(
                    ui,
                    &mut v.fugen,
                    [k, i],
                    &format!("{} · Kante {i} als gemeinsame Wand", e.name),
                );
            }
        }
    }
    v.fugen.retain(|p| moeglich.contains(p));
}
fn eintrag<T: PartialEq>(ui: &mut Ui, liste: &mut Vec<T>, wert: T, label: &str) {
    let mut aktiv = liste.contains(&wert);
    if ui.checkbox(&mut aktiv, label).changed() {
        if aktiv {
            liste.push(wert)
        } else {
            liste.retain(|v| *v != wert)
        }
    }
}
fn ebene(ui: &mut Ui, m: &Modell, ix: &mut usize, id: &str) {
    ComboBox::from_id_salt(id)
        .width(ui.available_width() - 12.)
        .selected_text(m.ebenen.get(*ix).map_or("Ebene wählen", |e| &e.name))
        .show_ui(ui, |ui| {
            for (i, e) in m.ebenen.iter().enumerate() {
                if let Some(z) = e.z {
                    ui.selectable_value(ix, i, format!("{} · {z:+.3}", e.name));
                }
            }
        });
}

impl Editor {
    pub fn aktiv(&self) -> bool {
        self.basis.is_some()
    }
    pub fn ausgang(&self, m: &Modell) -> bool {
        self.basis.as_ref() == Some(m)
    }
    pub fn zeigen(&mut self, ui: &mut Ui, m: &mut Modell, b: &mut Blatt, edit: bool) -> bool {
        if !self.aktiv() {
            if m.staffeln.is_empty() && (!edit || m.ebenen.iter().all(|e| e.kontur.is_empty())) {
                return false;
            }
            gruppe(ui, "HÖHENVERSATZ");
            super::wandfugen::zeigen(ui, m, b, edit, None);
            if b.wand.is_some() {
                return true;
            }
            if !m.staffeln.is_empty() {
                if let Some(l) = &m.lage {
                    ui.collapsing(crate::sprache::t("Richtung am Dach prüfen"),|ui|{
                        let r=crate::atelier::raum::dachvergleich::richtungen(m,l);
                        for (k,t) in [("ohneVersatz","Ohne Versatz"),("entwurf","Entwurf"),("umgekehrteRichtung","Gegenrichtung")] {
                            if let Some(x)=r[k]["rmsM"].as_f64(){ui.label(txt(format!("{t} · RMS {x:.3} m")));}
                            else if let Some(e)=r[k]["offen"].as_str(){ui.label(txt(e).color(WARNUNG));}
                        }
                        ui.label(txt("Höhenraster gegen Dachform. Ohne Festpunkt wird der Median je Variante abgezogen. Kein Messbeleg für die Fußböden."));
                        let teile=&r["einzelprobe"];
                        if let Some(d)=teile["abzugM"].as_f64() {
                            ui.label(bold(crate::sprache::satz!("Gleicher Höhenbezug · {d:.3} m"),13.));
                            if teile["fest"]!=true{
                                ui.label(txt(crate::sprache::satz!("Gemeinsamer Abzug aus {} unveränderten Dachpunkten am Hauptteil.",teile["bezugspunkte"])));
                            }
                            for t in teile["teile"].as_array().into_iter().flatten(){
                                ui.label(txt(crate::sprache::satz!("{} · {} Punkte",t["name"].as_str().unwrap_or_default(),t["anzahl"])));
                                if let(Some(a),Some(b),Some(c))=(t["entwurfRmsM"].as_f64(),t["ohneRmsM"].as_f64(),t["umgekehrtRmsM"].as_f64()){
                                    ui.label(txt(crate::sprache::satz!("RMS im Entwurf {a:.2} m · ohne Sprung {b:.2} m · umgekehrt {c:.2} m")));
                                }else{ui.label(txt("Zu wenige vergleichbare Stellen auf diesem Flügel.").color(WARNUNG));}
                            }
                        }
                    });
                }
            }
            for s in &m.staffeln {
                let dz = m.dz(&s.name);
                ui.label(bold(format!("{} · {dz:+.3} {}", s.name, m.einheit), 14.).color(TEAL));
                ui.label(txt(&s.grund));
                if !s.gebaeude.is_empty() {
                    ui.label(txt(crate::sprache::satz!("Kartenumriss · {}", s.gebaeude)));
                    if let Some(p) = m
                        .platten(b.ebene)
                        .unwrap_or_default()
                        .into_iter()
                        .find(|p| p.staffel == s.name)
                    {
                        if s.eigenstaendig()
                            || s.platten
                                .iter()
                                .any(|t| t.ebene == b.ebene && t.teilgeschoss.is_some())
                        {
                            if let Some(d) = abstand(&p.ring, &m.ebenen[b.ebene].kontur) {
                                ui.label(txt(crate::sprache::satz!(
                                    "Abstand zur Hauptkontur {d:.3} {}",
                                    m.einheit
                                )));
                            }
                        }
                        if let Some((r, h, n)) = m
                            .lage
                            .as_ref()
                            .and_then(|l| l.ringvergleich(m, &s.gebaeude, &p.ring))
                        {
                            ui.label(txt(crate::sprache::satz!(
                                "Karte · {n} Ecken · RMS {r:.3} m · max. {h:.3} m"
                            )));
                        }
                    }
                }
                if let (Some([von, bis]), Some(f)) = (s.bezug, s.anteil) {
                    if let Some((u, v)) = m.ebenen.get(von).zip(m.ebenen.get(bis)) {
                        ui.label(txt(crate::sprache::satz!(
                            "{f:+.3} × Abstand von {} bis {}",
                            u.name,
                            v.name
                        )));
                    }
                }
                if let Some(z) = m
                    .ebenen
                    .get(b.ebene)
                    .and_then(|e| e.z)
                    .filter(|_| s.platten.iter().any(|t| t.ebene == b.ebene))
                {
                    ui.label(txt(crate::sprache::satz!(
                        "Fußboden der Auswahl · {:+.3} {}",
                        z + dz,
                        m.einheit
                    )));
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button(crate::sprache::t("Im Aufriss")).clicked() {
                        b.teil = None;
                        b.ansicht(Sicht::Hoehen);
                    }
                    if ui.button(crate::sprache::t("Einzeln zeigen")).clicked() {
                        b.teil = Some(s.name.clone());
                        b.ansicht(Sicht::Hoehen);
                        b.wahl(None, None);
                    }
                    if edit && ui.button(crate::sprache::t("Versatz bearbeiten")).clicked() {
                        self.basis = Some(m.clone());
                        self.alt = Some(s.name.clone());
                        self.eingabe = Auswahl::lesen(m, s);
                    }
                });
            }
            if edit
                && ui
                    .button(crate::sprache::t("+ Gebäudeteil versetzen"))
                    .clicked()
            {
                self.basis = Some(m.clone());
                self.eingabe = Auswahl::default();
                if m.ebenen.len() >= 2 {
                    self.eingabe.stufe.bezug = Some([0, 1]);
                    self.eingabe.stufe.anteil = Some(0.);
                } else {
                    self.eingabe.stufe.versatz = Some(0.)
                }
            }
            if edit
                && m.lage.is_some()
                && m.gebaeude().len() > 1
                && ui
                    .button(crate::sprache::t("+ Weiteren Umriss anbauen"))
                    .clicked()
            {
                self.basis = Some(m.clone());
                self.eingabe = Auswahl::default();
                self.eingabe.stufe.versatz = Some(0.);
                self.neu = Some(Anbau::default());
            }
            return self.aktiv();
        }
        gruppe(ui, "GEBÄUDETEIL · HÖHEN");
        if !edit || !self.ausgang(m) {
            self.vorschau = None;
            ui.label(txt("Seit dem Beginn der Eingabe hat sich der Entwurf geändert. Bitte mit dem aktuellen Stand neu beginnen.").color(WARNUNG));
            if ui.button(crate::sprache::t("Eingabe schließen")).clicked() {
                *self = Default::default()
            }
            return true;
        }
        let alt = self.eingabe.clone();
        let vorher = self.neu.clone();
        let a = &mut self.eingabe;
        let s = &mut a.stufe;
        ui.label(txt("Name des Gebäudeteils"));
        ui.text_edit_singleline(&mut s.name);
        let mut anteil = s.anteil.is_some();
        if m.ebenen.len() > 1
            && ui
                .checkbox(&mut anteil, crate::sprache::t("An Geschossabstand binden"))
                .changed()
        {
            let d = s.delta(m).ok();
            s.anteil = anteil.then_some(0.);
            s.bezug = anteil.then_some([0, 1]);
            s.versatz = (!anteil).then_some(d.unwrap_or(0.));
        }
        if let (Some([x, y]), Some(q)) = (&mut s.bezug, &mut s.anteil) {
            ui.label(txt("Geschossabstand von … bis"));
            ebene(ui, m, x, "unten");
            ebene(ui, m, y, "oben");
            ui.horizontal_wrapped(|ui| {
                if ui.button("−½").clicked() {
                    *q = -0.5;
                }
                if ui.button("+½").clicked() {
                    *q = 0.5;
                }
                ui.add(
                    DragValue::new(q)
                        .speed(0.005)
                        .prefix(crate::sprache::t("Anteil ")),
                );
            });
        } else if let Some(v) = &mut s.versatz {
            ui.add(
                DragValue::new(v)
                    .speed(0.001)
                    .suffix(format!(" {}", m.einheit)),
            );
        }
        if let Ok(d) = s.delta(m) {
            ui.label(bold(format!("ΔZ {d:+.3} {}", m.einheit), 15.).color(TEAL));
        }
        ui.add(
            TextEdit::multiline(&mut s.grund)
                .desired_rows(2)
                .hint_text(crate::sprache::t("Beleg, Herleitung und Unsicherheit")),
        );
        let anbau = s.eigenstaendig();
        if let Some(v) = &mut self.neu {
            anbau_eingabe(ui, v, m, b);
            v.anteil = s.anteil;
            v.versatz = s.versatz;
            v.bezug = s.bezug;
            v.name = s.name.trim().to_owned();
            v.grund = s.grund.trim().to_owned();
        } else if anbau {
            ui.label(txt("Der eigene Umriss bleibt auch ohne Versatz erhalten. Für dieselbe Fußbodenhöhe 0 eingeben."));
            if !s.gebaeude.is_empty()
                && ui
                    .button(crate::sprache::t("Kartenkennung lösen"))
                    .clicked()
            {
                s.gebaeude.clear();
            }
            if let Some(l) = &m.lage {
                ComboBox::from_id_salt("anbau_bindung")
                    .selected_text(if s.gebaeude.is_empty() {
                        crate::sprache::t("Kartenkennung auswählen")
                    } else {
                        &s.gebaeude
                    })
                    .show_ui(ui, |ui| {
                        for g in m.gebaeude() {
                            if let Some(id) = g["id"].as_str().filter(|id| *id != l.id) {
                                ui.selectable_value(&mut s.gebaeude, id.to_owned(), id);
                            }
                        }
                    });
            }
            ui.collapsing(crate::sprache::t("Eigene Plattenkonturen"),|ui|{
                ui.label(txt("Die Plattenkanten lassen sich unabhängig von den Wandachsen ändern. Änderungen an den Wänden in den Bauteileigenschaften prüfen."));
                for t in &mut s.platten{
                    ui.collapsing(&m.ebenen[t.ebene].name,|ui|punkte(ui,&mut t.anbau,true));
                }
            });
        } else {
            ui.collapsing(crate::sprache::t("Geschossplatten und Schnittkanten"),|ui|{
            ui.label(txt("Für einen Teil zwei Ecknummern in der Reihenfolge des Umrisses wählen. Die Vorschau zeigt beide Platten."));
            for (k,e) in m.ebenen.iter().enumerate().filter(|(_,e)|!e.kontur.is_empty()){
                ui.push_id(k,|ui|{
                    let mut aktiv=s.platten.iter().any(|t|t.ebene==k);
                    if ui.checkbox(&mut aktiv,&e.name).changed(){
                        if aktiv{s.platten.push(Trennung{ebene:k,..Default::default()})}else{s.platten.retain(|t|t.ebene!=k)}
                    }
                    if let Some(t)=s.platten.iter_mut().find(|t|t.ebene==k){
                        if m.teilgeschosse.iter().any(|g|g.ebene==k) {
                            let vorher=t.teilgeschoss.clone();
                            ComboBox::from_id_salt("platte").selected_text(t.teilgeschoss.as_deref().unwrap_or("Hauptkontur")).width((ui.available_width()-12.).max(60.)).show_ui(ui,|ui|{
                                ui.selectable_value(&mut t.teilgeschoss,None,crate::sprache::t("Hauptkontur"));
                                for g in m.teilgeschosse.iter().filter(|g|g.ebene==k) {
                                    ui.selectable_value(&mut t.teilgeschoss,Some(g.name.clone()),format!("{} · {:+.3} {}",g.name,g.z,m.einheit));
                                }
                            });
                            if t.teilgeschoss!=vorher {
                                t.von=None;
                                t.bis=None;
                                t.weg.clear();
                            }
                            if t.teilgeschoss.is_some(){
                                ui.label(txt("Eigene Kontur auf derselben Ausgangshöhe. Der Versatz gilt für die gesamte Platte."));
                                return;
                            }
                        }
                        let mut ganz=t.von.is_none();
                        if ui.checkbox(&mut ganz,crate::sprache::t("Ganze Platte")).changed(){
                            t.von=(!ganz).then_some(0);
                            t.bis=(!ganz).then_some(e.kontur.len()/2);
                            t.weg.clear();
                        }
                        if let (Some(x),Some(y))=(&mut t.von,&mut t.bis){
                            for (id,wert) in [("Von",x),("Bis",y)]{
                                ComboBox::from_id_salt(id).selected_text(crate::sprache::satz!("{id} · Ecke {}",*wert)).show_ui(ui,|ui|{
                                    for(i,[x,y]) in e.kontur.iter().enumerate(){
                                        ui.selectable_value(wert,i,format!("{i} · X {x:.3} / Y {y:.3}"));
                                    }
                                });
                            }
                            for p in &mut t.weg{
                                ui.horizontal(|ui|{
                                    ui.add(DragValue::new(&mut p[0]).speed(0.01).prefix("X "));
                                    ui.add(DragValue::new(&mut p[1]).speed(0.01).prefix("Y "));
                                });
                            }
                            if ui.small_button(crate::sprache::t("+ Knick auf dem Rückweg")).clicked(){t.weg.push(e.kontur[t.bis.unwrap()]);}
                            if !t.weg.is_empty()&&ui.small_button(crate::sprache::t("Letzten Knick lösen")).clicked(){t.weg.pop();}
                            if ui.button(crate::sprache::t("Ecken im Grundriss zeigen")).clicked(){b.ebene(k);b.ansicht(Sicht::Grundriss);}
                        }
                    }
                });
            }
        });
        }
        if self.neu.is_none() {
            if !anbau && (!s.gebaeude.is_empty() || (m.lage.is_some() && m.gebaeude().len() > 1)) {
                ui.collapsing(crate::sprache::t("Zusätzlichen Kartenumriss zuordnen"),|ui|{
                    ui.label(txt("Nur für einen eigenen, bereits gezeichneten Flügel. Der gewählte Umriss liefert Dachproben und zählt nicht mehr zur Umgebung."));
                    if !s.gebaeude.is_empty() {
                        ui.label(txt(&s.gebaeude));
                        if ui.button(crate::sprache::t("Kartenkennung lösen")).clicked() { s.gebaeude.clear(); }
                    }
                    if let Some(l)=&m.lage {
                        let mut treffer = 0;
                        for g in m.gebaeude() {
                            let Some(id) = g["id"].as_str().filter(|id| *id!=l.id && !id.is_empty()) else {continue};
                            if m.staffeln.iter().any(|z|z.gebaeude==id && Some(&z.name)!=self.alt.as_ref()) || !s.deckt_karte(m,l,g) {continue;}
                            treffer+=1;
                            ui.selectable_value(&mut s.gebaeude,id.to_owned(),id);
                        }
                        if treffer==0 {ui.label(txt("Keine weitere Kartenfläche über den ausgewählten Platten gefunden."));}
                    }
                });
            }
            let mut auto = a.waende.is_none();
            if ui
                .add_enabled(
                    !anbau,
                    Checkbox::new(&mut auto, "Wände über die Teilplatten bestimmen"),
                )
                .changed()
            {
                a.waende = if auto {
                    None
                } else {
                    Some(a.waende_in_platten(m).unwrap_or_default())
                };
            }
            if let Some(ids) = &mut a.waende {
                ui.collapsing(
                    crate::sprache::satz!("{} Wände einzeln zugeordnet", ids.len()),
                    |ui| {
                        for p in &a.stufe.platten {
                            ui.collapsing(&m.ebenen[p.ebene].name, |ui| {
                                for w in m.waende.iter().filter(|w| w.ebene == p.ebene) {
                                    eintrag(ui, ids, w.id.clone(), &w.id);
                                }
                            });
                        }
                    },
                );
            }
            ui.collapsing(crate::sprache::t("Dächer, Balkone und Treppen"), |ui| {
                for (i, d) in m.daecher.iter().enumerate() {
                    eintrag(
                        ui,
                        &mut a.daecher,
                        i,
                        &format!("Dach {} · {} · Traufe {:.3}", i + 1, d.art, d.traufe),
                    );
                }
                for (i, f) in m.flaechen.iter().enumerate() {
                    eintrag(
                        ui,
                        &mut a.flaechen,
                        i,
                        &format!("{} · Z {:.3}", f.name, f.z),
                    );
                }
                for (i, t) in m.treppen.iter().enumerate() {
                    eintrag(
                        ui,
                        &mut a.treppen,
                        i,
                        &format!("Treppe {} · {}", i + 1, m.ebenen[t.ebene].name),
                    );
                }
            });
            if let Some(au) = &m.ausbau {
                ui.collapsing(crate::sprache::t("Baudetails und Wiederholungen"), |ui| {
                    ui.add(
                        TextEdit::singleline(&mut self.filter)
                            .hint_text(crate::sprache::t("Detail suchen")),
                    );
                    for (i, d) in au.details.iter().enumerate().filter(|(_, d)| {
                        d.name.to_lowercase().contains(&self.filter.to_lowercase())
                    }) {
                        ui.push_id(i, |ui| {
                            eintrag(ui, &mut a.details, i, &d.name);
                            if a.details.contains(&i) {
                                a.kopien.remove(&i);
                            } else if !d.versatz.is_empty() {
                                ui.collapsing(crate::sprache::t("Einzelne auswählen"), |ui| {
                                    for (j, h) in d.kopien().enumerate() {
                                        eintrag(
                                            ui,
                                            a.kopien.entry(i).or_default(),
                                            j,
                                            &format!("Nr. {j} · ΔZ {:+.3}", h[2]),
                                        );
                                    }
                                });
                            }
                        });
                    }
                    a.kopien.retain(|_, v| !v.is_empty());
                });
            }
            ui.collapsing(crate::sprache::t("Lokale Fassadenbezüge"),|ui|{
            ui.label(txt("Nur vollständig mitbewegte Fassaden auswählen. Lokale Passpunkte und Kontrollen bleiben unverändert."));
            for q in &m.bildbezuege{
                if let Some(f)=&q.fassade{eintrag(ui,&mut a.bilder,q.bild,&format!("#{} · {}",q.bild,f.bezug));}
            }
        });
        }
        if alt != *a || vorher != self.neu {
            self.fehler.clear();
            self.vorschau = None;
        }
        if ui.button(crate::sprache::t("Vorschau prüfen")).clicked() {
            self.fehler.clear();
            let v = if let Some(neu) = &self.neu {
                let mut v = m.clone();
                neu.clone().ergaenzen(&mut v).map(|_| v)
            } else {
                a.vorschau(m, self.alt.as_deref())
            };
            match v {
                Ok(v) => {
                    self.vorschau = Some(v);
                    b.teil = None;
                    b.ansicht(Sicht::Hoehen);
                }
                Err(e) => {
                    self.fehler = e;
                    self.vorschau = None;
                }
            }
        }
        if let Some(n) = self.alt.as_ref().filter(|_| !anbau) {
            if ui
                .button(crate::sprache::t("Versatz lösen · Vorschau"))
                .clicked()
            {
                let mut v = m.clone();
                match Auswahl::loesen(&mut v, n).and_then(|_| v.pruefen()) {
                    Ok(()) => {
                        self.vorschau = Some(v);
                        self.fehler.clear();
                        b.ansicht(Sicht::Hoehen);
                    }
                    Err(e) => {
                        self.fehler = e;
                        self.vorschau = None;
                    }
                }
            }
        }
        if !self.fehler.is_empty() {
            ui.label(txt(&self.fehler).color(WARNUNG));
        }
        if self.vorschau.is_some()
            && primary(ui, crate::sprache::t("Geprüfte Vorschau übernehmen")).clicked()
        {
            *m = self.vorschau.take().unwrap();
            *self = Default::default();
        } else if ui.button(crate::sprache::t("Abbrechen")).clicked() {
            *self = Default::default();
        }
        true
    }
}
