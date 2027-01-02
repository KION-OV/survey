//! Der lokale Befund gehört zur Vorschau. Die Entscheidung bleibt beim Anwender.
use super::*;

fn befund(ui: &mut Ui, v: &mut Vorschlag, gueltig: bool, agent: bool) -> Option<Entscheid> {
    let p = &v.pruefung;
    let n = p.befunde.len();
    let mut aktion = None;
    ui.separator();
    ui.label(bold("Lokale Prüfung", 13.));
    if let Some(e) = &p.sperre {
        ui.label(txt(crate::ki::anzeigen(e)).color(RED));
        return None;
    }
    if v.neu.einheit != "m" {
        ui.label(txt("Relativ · Maßstab mit einer bekannten Strecke belegen.").color(WARNUNG));
    }
    if n == 0 {
        ui.label(txt(if p.teile == 0 {
            crate::sprache::t("Keine geänderte Wand oder Öffnung für den Vergleich.")
        } else {
            crate::sprache::t(
                "Keine Auffälligkeit bei den geprüften Merkmalen. Die Maßkontrolle bleibt separat.",
            )
        }));
        return None;
    }
    let konflikt = p
        .befunde
        .iter()
        .filter(|b| b.art == Art::Widerspruch)
        .count();
    let offen = p.befunde.iter().filter(|b| b.art == Art::Offen).count();
    let hinweise = n - konflikt - offen;
    ui.label(txt(crate::sprache::satz!(
        "{} {} · {konflikt} {} · {offen} offen · {hinweise} {}",
        p.teile,
        if p.teile == 1 { "Bauteil" } else { "Bauteile" },
        if konflikt == 1 {
            "Widerspruch"
        } else {
            "Widersprüche"
        },
        if hinweise == 1 { "Hinweis" } else { "Hinweise" }
    )));
    if n > 1 {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(v.befund > 0, Button::new("‹"))
                .on_hover_text(crate::sprache::t("Voriger Befund"))
                .clicked()
            {
                v.befund -= 1;
            }
            ComboBox::from_id_salt("lokaler-befund")
                .selected_text(crate::sprache::satz!("Befund {} von {n}", v.befund + 1))
                .width((ui.available_width() - 44.).clamp(99., 172.))
                .show_ui(ui, |ui| {
                    ui.set_max_width(232.);
                    for (i, b) in p.befunde.iter().enumerate() {
                        ui.selectable_value(&mut v.befund, i, format!("{} · {}", b.id, b.grund));
                    }
                });
            if ui
                .add_enabled(v.befund + 1 < n, Button::new("›"))
                .on_hover_text(crate::sprache::t("Nächster Befund"))
                .clicked()
            {
                v.befund += 1;
            }
        });
    }
    let b = &p.befunde[v.befund];
    let (label, farbe) = match b.art {
        Art::Widerspruch => ("Widerspruch", RED),
        Art::Offen => ("Offen", WARNUNG),
        Art::Pruefen => ("Prüfen", TEAL),
    };
    ui.label(bold(format!("{} · {label}", b.id), 13.).color(farbe));
    ui.label(&b.grund);
    ui.label(txt(&b.schritt).color(INK));
    if let Some(l) = v.neu.luecke(&b.id) {
        if l.status(&v.neu) != crate::atelier::sichtluecken::Status::Geklaert {
            ui.label(txt(crate::sprache::satz!(
                "Blickrichtung · {}",
                crate::ki::anzeigen(&l.blick)
            )));
        }
    }
    ui.horizontal_wrapped(|ui| {
        for (m,neu,titel) in [(&v.alt,false,"Vorher"),(&v.neu,true,"Nachher")] {
            if let Some(op)=vergleich::sprung(m,&b.id,neu) {
                if ui.add_enabled(gueltig, Button::new(titel)).on_hover_text(crate::sprache::t("Bauteil im Modell auswählen")).clicked(){
                    aktion=Some(op);
                }
            }
        }
        if agent && ui.add_enabled(gueltig,Button::new(bold("Nachprüfung …",12.5).color(TEAL)).frame(false))
            .on_hover_text(crate::sprache::t("Bereitet einen Folgeauftrag für genau dieses Bauteil vor. Du prüfst die Quellen und sendest selbst.")).clicked(){
            aktion=Some(Entscheid::Nachpruefung(b.id.clone(), b.frage()));
        }
    });
    aktion
}

pub(super) fn zeigen(
    ui: &mut Ui,
    v: &mut Vorschlag,
    basis: &Modell,
    edit: bool,
    agent: bool,
    wahl: Option<&str>,
) -> Option<Entscheid> {
    let gueltig = v.alt == *basis;
    let mut aktion = None;
    let [neu, anders, entfernt] = v.vergleich.zaehler;
    Frame::new().fill(WHITE).stroke(Stroke::new(1_f32, if gueltig {TEAL} else {RED}))
        .inner_margin(10).corner_radius(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(bold("Vorschlag prüfen",15.));
            if !gueltig {
                ui.label(txt("Der Projektstand hat sich geändert. Die Vorschau ist gesperrt. Bitte den Auftrag neu stellen.").color(RED));
            }
            if !edit {
                ui.label(txt("Die Quelle ist schreibgeschützt. Öffne ein eigenes Aufmaß zum Bearbeiten.").color(WARNUNG));
            }
            let m=&v.alt;
            if v.neu.adresse != m.adresse || v.neu.ort != m.ort || v.neu.lage != m.lage {
                ui.label(bold(&v.neu.adresse, 13.).color(TEAL));
                if m.lage.is_some() && v.neu.lage.is_none() {
                    ui.label(txt("Die bisherige Kartenzuordnung wird gelöst.").color(WARNUNG));
                }
                if let Some(o) = &v.neu.ort {
                    ui.label(txt(crate::sprache::satz!(
                        "{} amtliche Umrisse · {} OSM · Höhenraster {}",
                        v.neu.gebaeude().len(),
                        o["osm"].as_array().map_or(0, Vec::len),
                        if o["hoehen"].is_object() {
                            "geladen"
                        } else {
                            "offen"
                        }
                    )));
                    if o["treffer"].is_null() {
                        ui.label(
                            txt(o["offen"][0].as_str().unwrap_or("Hausnummer offen"))
                                .color(WARNUNG),
                        );
                    }
                }
            }
            ui.label(txt(crate::sprache::satz!(
                "{} Ebenen · {} Wände · {} Öffnungen",
                v.neu.ebenen.len(),
                v.neu.waende.len(),
                v.neu
                    .waende
                    .iter()
                    .map(|w| w.oeffnungen.len())
                    .sum::<usize>()
            )));
            let neue=v.neu.alternativen.iter().skip(m.alternativen.len()).collect::<Vec<_>>();
            let ruht=neue.iter().map(|a|a.objekte.len()).sum::<usize>();
            let doppelt=v.neu.zuordnungen.iter().skip(m.zuordnungen.len()).filter(|z|z.zusammengefasst).count();
            let weg=entfernt.saturating_sub(ruht+doppelt);
            if doppelt > 0 {ui.label(txt(crate::sprache::satz!("{doppelt} Öffnungen zusammengeführt")).color(WARNUNG));}
            ui.label(txt(crate::sprache::satz!("{neu} neu · {anders} geändert · {weg} entfernt")));
            if ruht>0{
                ui.label(bold(crate::sprache::satz!("{ruht} Öffnungen zurückstellen"),13.).color(WARNUNG));
                for a in neue{
                    for x in &a.objekte{ui.label(txt(crate::sprache::satz!("{} ruht · {} bleibt",x.oeffnung.id,x.stattdessen)));}
                    for d in &a.details{ui.label(txt(crate::sprache::satz!("Detail ausblenden · {}",d.name)));}
                    ui.label(txt(crate::ki::anzeigen(&a.beleg)));
                }
                ui.label(txt("Die früheren Ansätze bleiben unter Eigenschaften → Zurückgestellte Öffnungen verfügbar."));
            }
            for k in v.neu.ausladungen.iter().skip(m.ausladungen.len()){
                let p=&k.auftrag;
                ui.label(bold(crate::sprache::satz!("Balkontiefe {:.3} → {:.3} m",p.bisher_m,p.tiefe_m),13.).color(TEAL));
                ui.label(txt(crate::sprache::satz!("Bildannahme ab Wandachse · {}",k.waende.join(", "))));
                ui.label(txt(crate::sprache::satz!("{} Flächen · {} Darstellungsdetails",p.flaechen.len(),p.details.len())));
                ui.label(txt(crate::ki::anzeigen(&p.beleg)));
            }
            let auftraege=v.neu.sichtluecken.len().saturating_sub(m.sichtluecken.len());
            if auftraege>0 {
                ui.label(bold(crate::sprache::satz!("Nachaufnahme an {auftraege} Wänden"),13.).color(WARNUNG));
                ui.label(txt("Die Markierung ergänzt keine Öffnungen. Unter Fenster prüfen siehst du die betroffenen Flächen."));
            }
            if weg > 0 {
                ui.label(txt("Enthält Löschungen").color(RED));
            }
            if let Some(op) = befund(ui,v,gueltig,agent) {aktion=Some(op);}
            ui.separator();
            if v.konflikt() {
                ui.checkbox(&mut v.bestaetigt,crate::sprache::t("Widersprüche geprüft · als Entwurf behalten"))
                    .on_hover_text(crate::sprache::t("Die Übernahme ersetzt keine Messung. Offene Angaben und Belege bleiben im Entwurf."));
            }
            ui.horizontal_wrapped(|ui|{
                ui.label(txt("Im Modell"));
                ui.add_enabled_ui(gueltig,|ui|{
                    let neu = ui.selectable_value(&mut v.zeigen,true,crate::sprache::t("Nachher")).clicked();
                    let alt = ui.selectable_value(&mut v.zeigen,false,crate::sprache::t("Vorher")).clicked();
                    if neu || alt {
                        let blick = if v.zeigen { &v.neu } else { &v.alt };
                        aktion=Some(wahl.and_then(|id|vergleich::sprung(blick,id,v.zeigen)).unwrap_or(Entscheid::Ansicht));
                    }
                });
            });
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(edit && v.bereit(basis).is_ok(), Button::new(bold("Übernehmen",13.).color(WHITE))
                        .fill(INK).min_size(vec2(0.,32.))).clicked(){aktion=Some(Entscheid::Ja);}
                if ui.button(crate::sprache::t("Verwerfen")).clicked(){aktion=Some(Entscheid::Nein);}
                if agent && ui.add_enabled(gueltig, Button::new(crate::sprache::t("Anpassen")))
                    .on_hover_text(crate::sprache::t("Eine Korrektur für diesen Vorschlag eingeben")).clicked(){aktion=Some(Entscheid::Korrektur);}
            });
            ui.horizontal_wrapped(|ui|{
                if ui.link(crate::sprache::t("Auftrag ändern …")).on_hover_text(crate::sprache::t("Vorschau schließen und den ursprünglichen Auftrag überarbeiten")).clicked(){
                    aktion=Some(Entscheid::Auftrag);
                }
                if v.vorher.is_some() && ui.add_enabled(gueltig,Button::new(txt("Vorige Fassung").color(TEAL)).frame(false))
                    .on_hover_text(crate::sprache::t("Die letzte Korrektur der Vorschau zurücknehmen")).clicked(){
                    aktion=Some(Entscheid::Zurueck);
                }
            });
            CollapsingHeader::new(crate::sprache::t("Änderungen je Bauteil"))
                .id_salt(("geometrie",&v.neu.lauf))
                .default_open(neu + anders + entfernt <= 3)
                .show(ui,|ui|{
                    if let Some(op)=v.vergleich.zeigen(ui, gueltig, v.zeigen, wahl, agent, edit) {
                        aktion=Some(op);
                    }
                });
            ui.collapsing(crate::sprache::t("Belege und offene Punkte"), |ui| {
                ui.label(txt(crate::atelier::messbuch::kurz(&v.neu)));
                if let Some(l)=v.neu.protokoll.last().filter(|l|l.id==v.neu.lauf) {
                    if l.bilder.is_empty(){
                        ui.label(txt("Keine nummerierten Originale in diesem Lauf."));
                    } else {
                        ui.label(txt(crate::sprache::satz!("Für diesen Lauf · {}",l.bilder.iter().map(|n|format!("#{n}")).collect::<Vec<_>>().join(", "))));
                    }
                    ui.label(txt(crate::sprache::satz!("{} Modellansichten · {} Überlagerungen",l.ansichten,l.ueberlagerungen.len())));
                }
                for s in &v.neu.hinweise {
                    ui.label(txt(crate::ki::anzeigen(s)));
                }
            });
        });
    aktion
}
