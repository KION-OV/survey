//! Varianten desselben Motivs unabhängig vom Undo-Verlauf aufbewahren.
use super::*;
use crate::atelier::alternative::{Detail, Paar, Vorschlag};

pub(super) fn ablage(ui: &mut Ui, m: &mut Modell, b: &mut Blatt, edit: bool) {
    if m.alternativen.is_empty() {
        return;
    }
    let n = m
        .alternativen
        .iter()
        .map(|a| a.objekte.len())
        .sum::<usize>();
    let mut ruecknahme = None;
    ui.collapsing(crate::sprache::satz!("Zurückgestellte Öffnungen · {n}"),|ui|{
        ui.label(txt("Die früheren Zuordnungen bleiben gespeichert. Gezählt und gezeichnet sind nur die aktiven Varianten."));
        for (i,a) in m.alternativen.iter().enumerate(){
            ui.push_id(i,|ui|{
                for p in &a.objekte{
                    ui.label(bold(crate::sprache::satz!("{} auf {} ruht",p.oeffnung.id,p.wand),13.).color(WARNUNG));
                    ui.label(txt(crate::sprache::satz!("{} · Breite {:.3} {} · {}",p.oeffnung.art,p.oeffnung.breite,m.einheit,p.oeffnung.quelle)));
                    if ui.small_button(crate::sprache::satz!("Aktiv · {} zeigen",p.stattdessen)).clicked(){
                        if let Some((j,w,l))=m.waende.iter().enumerate().find_map(|(j,w)|w.oeffnungen.iter().position(|o|o.id==p.stattdessen).map(|l|(j,w,l))){
                            b.ebene(w.ebene);
                            b.wahl(Some(j),Some(l));
                            b.ansicht(Sicht::Schnitt);
                        }
                    }
                }
                for d in &a.details{ui.label(txt(crate::sprache::satz!("Ausgeblendet · {}",d.name)));}
                ui.label(txt(&a.beleg));
                if ui.add_enabled(edit,Button::new(crate::sprache::t("Gruppe wieder aufnehmen"))).on_hover_text(crate::sprache::t("Auch die früheren Objekte und Details wieder anzeigen und zählen. Die aktiven Objekte bleiben erhalten.")).clicked(){ruecknahme=Some(i);}
                ui.separator();
            });
        }
        if let Some(i)=ruecknahme{
            if let Err(e)=m.wieder_aufnehmen(i){ui.label(txt(e).color(WARNUNG));}
            else{b.wahl(None,None);}
        }
    });
}

#[derive(Clone, Default)]
struct Entwurf {
    beleg: String,
    ziel: String,
    details: std::collections::BTreeSet<usize>,
    filter: String,
    fehler: String,
}

pub(super) fn vorschlag(ui: &mut Ui, m: &mut Modell, b: &mut Blatt, k: usize, j: usize) -> bool {
    let Some(w) = m.waende.get(k) else {
        return false;
    };
    let Some(o) = w.oeffnungen.get(j) else {
        return false;
    };
    if w.fixiert || o.anschlag.is_some() || o.plan_als_tuer || !o.weiter_in.is_empty() {
        return false;
    }
    if m.alternativen
        .iter()
        .flat_map(|a| &a.objekte)
        .any(|p| p.stattdessen == o.id)
    {
        ui.label(
            txt("Das ist die aktive Zuordnung. Unter Projekt findest du die frühere Alternative.")
                .color(TEAL),
        );
        return false;
    }
    let id = Id::new(("alternativ", &m.id, &w.id, &o.id));
    let mut v = ui
        .data_mut(|d| d.get_temp::<Entwurf>(id))
        .unwrap_or_default();
    let mut anwenden = None;
    CollapsingHeader::new(crate::sprache::t("Doppelerfassung zurückstellen"))
        .id_salt(id)
        .show(ui, |ui| {
            ui.label(txt(crate::sprache::satz!(
                "{} bis zur Klärung ausblenden. Welche andere Öffnung zeigt dasselbe Bildmotiv?",
                o.id
            )));
            ComboBox::from_id_salt(("alternative", id))
                .width(ui.available_width() - 12.)
                .selected_text(if v.ziel.is_empty() {
                    crate::sprache::t("Aktive Öffnung wählen")
                } else {
                    v.ziel.as_str()
                })
                .show_ui(ui, |ui| {
                    ui.add(
                        TextEdit::singleline(&mut v.filter)
                            .hint_text(crate::sprache::t("Geschoss, Wand oder Kennung")),
                    );
                    let suche = v.filter.to_lowercase();
                    for a in m.waende.iter().filter(|a| a.id != w.id && !a.fixiert) {
                        for obj in a
                            .oeffnungen
                            .iter()
                            .filter(|q| q.art == o.art && q.weiter_in.is_empty())
                        {
                            let name =
                                format!("{} · {} · {}", obj.id, a.id, m.ebenen[a.ebene].name);
                            if name.to_lowercase().contains(&suche) {
                                ui.selectable_value(&mut v.ziel, obj.id.clone(), name)
                                    .on_hover_text(&obj.quelle);
                            }
                        }
                    }
                });
            if let Some(a) = &m.ausbau {
                ui.collapsing(
                    crate::sprache::satz!("Details mit ausblenden · {}", v.details.len()),
                    |ui| {
                        ScrollArea::vertical().max_height(155.).show(ui, |ui| {
                            for (n, d) in a
                                .details
                                .iter()
                                .enumerate()
                                .filter(|(_, d)| !d.verdeckt && !d.dach)
                            {
                                let mut aktiv = v.details.contains(&n);
                                if ui
                                    .checkbox(&mut aktiv, format!("{} · {}", n, d.name))
                                    .changed()
                                {
                                    if aktiv {
                                        v.details.insert(n);
                                    } else {
                                        v.details.remove(&n);
                                    }
                                }
                            }
                        });
                    },
                );
            }
            ui.add(
                TextEdit::multiline(&mut v.beleg)
                    .desired_rows(2)
                    .hint_text(crate::sprache::t("Bildbeleg und Grund der Entscheidung"))
                    .char_limit(1200),
            );
            if !v.fehler.is_empty() {
                ui.label(txt(&v.fehler).color(WARNUNG));
            }
            if ui
                .add_enabled(
                    !v.beleg.trim().is_empty() && !v.ziel.is_empty(),
                    Button::new(crate::sprache::satz!("{} zurückstellen", o.id)),
                )
                .clicked()
            {
                let details = v
                    .details
                    .iter()
                    .filter_map(|&index| {
                        Some(Detail {
                            index,
                            name: m.ausbau.as_ref()?.details.get(index)?.name.clone(),
                        })
                    })
                    .collect();
                anwenden = Some(Vorschlag {
                    paare: vec![Paar {
                        wand: w.id.clone(),
                        id: o.id.clone(),
                        stattdessen: v.ziel.clone(),
                    }],
                    beleg: v.beleg.clone(),
                    details,
                });
            }
        });
    let mut erfolg = false;
    if let Some(a) = anwenden {
        match m.zurueckstellen(a) {
            Err(e) => v.fehler = e,
            Ok(()) => {
                b.wahl(None, None);
                v = Entwurf::default();
                erfolg = true;
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(id, v));
    erfolg
}
