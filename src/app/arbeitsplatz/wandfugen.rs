//! Manuelle Kontrolle der Nennachsen. Vorschau im Schnitt vor dem Binden.
use super::*;
use crate::atelier::fuge::Fuge;

pub(super) fn zeigen(ui: &mut Ui, m: &mut Modell, b: &mut Blatt, edit: bool, wand: Option<usize>) {
    if m.staffeln.is_empty() || b.loch.is_some() {
        return;
    }
    let alle = m.anschluesse();
    let gefiltert = alle
        .iter()
        .filter(|q| {
            wand.is_none_or(|i| {
                m.waende
                    .get(i)
                    .is_some_and(|w| w.id == q.unten || w.id == q.oben)
            })
        })
        .collect::<Vec<_>>();
    if gefiltert.is_empty() {
        return;
    }
    let einheit = if m.einheit == "m" { "m" } else { "rel." };
    let offen = gefiltert.iter().filter(|f| f.beleg.is_none()).count();
    let zeile = if offen > 0 {
        format!("Wandanschlüsse · {offen} offen")
    } else {
        format!("Wandanschlüsse · {} gebunden", gefiltert.len())
    };
    let farbe = if offen == 0 { TEAL } else { WARNUNG };
    CollapsingHeader::new(bold(zeile,14.).color(farbe)).default_open(wand.is_some()).id_salt(("anschluss",&m.id,wand)).show(ui,|ui|{
        if alle.len()>=1024{ui.label(txt("Nur die ersten 1024 Anschlüsse sichtbar.").color(WARNUNG));}
        for f in gefiltert{
            let key=Id::new(("wandfuge",&m.id,&f.unten,&f.oben));
            let (j,k)=(m.waende.iter().position(|w|w.id==f.unten).unwrap(),m.waende.iter().position(|w|w.id==f.oben).unwrap());
            ui.push_id(key,|ui|{
                ui.label(bold(format!("{} → {} · {:.3} {einheit}",f.unten,f.oben,f.laenge),14.));
                ui.label(txt(crate::sprache::satz!("Kopf aus Eingabe {:+.3} · Fuß oben {:+.3} {einheit}",f.eingabe_kopf_z,f.anschluss_z)));
                ui.label(txt(crate::sprache::satz!("Überdeckung vor Bindung {:.3} {einheit} · {}",f.ueberdeckung,if f.gegenlaeufig{"Gegenrichtung"}else{"gleiche Richtung"})));
                if f.dachbindung_unten{ui.label(txt("Bei Bindung endet die untere Wand am Fuß der oberen Wand. Die bisherige Verlängerung zum Dach ruht.").color(WARNUNG));}
                if ui.button(crate::sprache::t("Im Schnitt prüfen")).clicked(){
                    b.ebene(m.waende[j].ebene);
                    b.wahl(Some(j),None);
                    b.teilen=false;
                    b.ansicht(Sicht::Schnitt);
                    b.fit();
                }
                if let Some(beleg)=&f.beleg{
                    ui.label(txt(crate::sprache::satz!("Gebunden · Höhe unten {:.3} {einheit} · {beleg}",f.hoehe_unten)).color(TEAL));
                    if ui.add_enabled(edit && !m.waende[j].fixiert && !m.waende[k].fixiert,Button::new(crate::sprache::t("Bindung lösen"))).on_hover_text(crate::sprache::t("Die ursprünglichen Höhen und Dachzuordnungen gelten wieder.")).clicked(){
                        m.wandfugen.retain(|v|v.unten!=f.unten);
                    }
                }else if let Some(h)=&f.hindernis{ui.label(txt(h).color(WARNUNG));}
                else{
                    ui.label(txt(crate::sprache::satz!("Vorschlag · Höhe unten {:.3} {einheit}. Beide Wandkennungen bleiben erhalten. Die Fuge folgt dem oberen Fußpunkt.",f.hoehe_unten)));
                    if edit{
                        let mut text=ui.data_mut(|d|d.get_temp::<String>(key)).unwrap_or_default();
                        ui.add(TextEdit::multiline(&mut text).hint_text(crate::sprache::t("Beleg oder Begründung der Annahme")).char_limit(1200).desired_rows(2));
                        if ui.add_enabled(!text.trim().is_empty(),Button::new(crate::sprache::t("Kopf an oberen Fuß binden"))).clicked(){
                            if let Err(e)=m.verbinden(vec![Fuge{unten:f.unten.clone(),oben:f.oben.clone(),beleg:text.trim().to_owned()}]){
                                ui.label(txt(e).color(WARNUNG));
                            }else{text.clear();}
                        }
                        ui.data_mut(|d|d.insert_temp(key,text));
                    }
                }
                ui.separator();
            });
        }
        ui.label(txt("Nennhöhen auf derselben Achse. Die Bindung ist ein Entwurf. Wandstärken und konstruktive Anschlüsse gesondert prüfen."));
    });
}
