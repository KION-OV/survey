//! Zusätzliche Bildablesungen an derselben Maßgruppe.
use super::*;
use crate::atelier::{bildbezug::bildfolge, messbuch::bildmass::Bildmass};

fn annahme(f: &mut Formular, ab: &Bildmass, nr: usize) {
    let n = ab.feld;
    let art = if ab.fassade {
        Methode::Bild
    } else {
        Methode::Plan
    };
    let text = Belegform {
        methode: art,
        quelle: ab.beleg(nr),
        notiz: format!(
            "Abgelesen · {} · Keine unabhängige Messung. Vor Ort prüfen.",
            ab.name()
        ),
        ..Default::default()
    };
    f.text.werte[n] = [dez(Some(ab.wert)), String::new()];
    f.text.setzen[n] = false;
    if f.text.werte.len() == 1 {
        f.text.standard = text;
        f.text.einzel.clear();
    } else {
        f.text.einzel.resize_with(f.text.werte.len(), || None);
        f.text.einzel[n] = Some(text);
    }
    f.fehler.clear();
}

pub(super) fn anzeige(
    ui: &mut Ui,
    m: &Modell,
    p: &Pruefung<'_>,
    f: &mut Formular,
) -> AktionMessung {
    let mut aktion = AktionMessung::Nichts;
    let Some(w) = p
        .ziel
        .wand()
        .and_then(|id| m.waende.iter().find(|w| w.id == id))
    else {
        return aktion;
    };
    if matches!(p.ziel, Ziel::Lage(_)) || m.einheit != "m" {
        return aktion;
    }
    let verfuegbar = m
        .bildbezuege
        .iter()
        .filter(|b| {
            if let Some(q) = &b.fassade {
                !matches!(p.ziel, Ziel::Dicke(_))
                    && q.staffel == w.staffel
                    && q.station(w.a).is_some()
                    && q.station(w.b).is_some()
            } else {
                b.ebene == w.ebene
            }
        })
        .collect::<Vec<_>>();
    if verfuegbar.is_empty() && p.bilder.is_empty() {
        return aktion;
    }
    let mut anzahl = 0;
    for v in &p.bilder {
        if v.foto.zurueckgestellt.is_empty() && (v.veraltet || v.konflikt) {
            anzahl += 1;
        }
    }
    let label = if anzahl > 0 {
        format!("Bildvergleich · {anzahl} zu klären")
    } else if p.bilder.is_empty() {
        "Im Original nachmessen".into()
    } else {
        format!("Bildmaße vergleichen ({})", p.bilder.len())
    };
    CollapsingHeader::new(RichText::new(label).color(if anzahl>0{RED}else{TEAL}))
        .id_salt(("bildmasse",&p.ziel.titel(),p.bilder.len())).default_open(!p.bilder.is_empty())
        .show(ui,|ui|{
            if !verfuegbar.is_empty(){
                ui.add_enabled_ui(!f.offen(),|ui|{
                    ui.menu_button(crate::sprache::t("Neue Bildstrecke …"),|ui|{
                        ui.set_max_width(320.);
                        ScrollArea::vertical().max_height(280.).show(ui,|ui|{
                            for b in &verfuegbar{
                                let vert=b.fassade.is_some();
                                let titel=format!("#{} · {}",b.bild,if vert{"Fassade"}else{"Grundriss"});
                                if let Err(e)=b.berechnen(){ui.label(txt(format!("{titel} · {e}")));continue;}
                                ui.label(txt(titel));
                                ui.horizontal_wrapped(|ui|{
                                    for (k,name) in p.ziel.namen().iter().enumerate(){
                                        if (vert||!matches!(k,1|3)) && ui.button(*name).clicked(){
                                            aktion=AktionMessung::Bild(p.ziel.clone(),b.bild,k,None);
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }
                        });
                    });
                });
            }
            if p.bilder.is_empty(){return;}
            ui.label(txt("Differenzen in mm · Bild minus Vergleichswert. Die Kontrolle der Entzerrung belegt keine Maßgenauigkeit."));
            let folge=bildfolge(&m.quellen);
            for v in p.bilder.iter().rev(){
                let ab=v.foto;
                let k=ab.feld;
                let aktiv=ab.zurueckgestellt.is_empty();
                let warn=aktiv&&(v.konflikt||v.veraltet);
                let d=|wert:Option<f64>|wert.map_or_else(||"offen".into(),|x|format!("{:+.1}",(ab.wert-x)*1000.).replace('.',","));
                let zeile=p.reihe.and_then(|r|r.werte.get(k));
                ui.push_id(("bildmass",v.index),|ui|{
                    ui.separator();
                    ui.label(bold(crate::sprache::satz!("Bild {} · {} · {} m",ab.bild,ab.name(),mass(Some(ab.wert))),14.));
                    ui.label(txt(v.status()).color(if warn {RED}else{SUB}));
                    ui.label(txt(crate::sprache::satz!("Modell {}   Messung {}   Kontrolle {}",
                        d(p.werte[k]),d(zeile.and_then(|q|q.messung)),d(zeile.and_then(|q|q.kontrolle)))));
                    if !aktiv{ui.label(txt(crate::sprache::satz!("Grund · {}",ab.zurueckgestellt)));}
                    ui.horizontal_wrapped(|ui|{
                        ui.menu_button(crate::sprache::t("Beleg"),|ui|{
                            ui.set_max_width(290.);
                            ui.label(txt(format!("{}{}",if ab.fassade{"Fassade"}else{"Grundriss"},ab.zeit.as_ref().map_or_else(String::new,|t|format!(" · {t}")))));
                            ui.label(txt(crate::sprache::satz!("Querversatz {:.1} mm · Passpunkte RMS {:.1} mm",1000.*ab.quer,1000.*ab.rms)));
                            ui.label(txt(crate::sprache::satz!("Bildkontrolle maximal {} m",mass(ab.kontrolle))));
                            for q in ab.uv{ui.label(txt(crate::sprache::satz!("Bildpunkt {:.5} / {:.5}",q[0],q[1])));}
                            ui.add(Label::new(txt(&ab.sha)).wrap());
                        });
                        let original=folge.get(ab.bild-1).is_some_and(|q|ab.original(q));
                        if ui.add_enabled(!f.offen()&&original,Button::new(crate::sprache::t("Im Bild"))).on_disabled_hover_text(crate::sprache::t("Zuerst die Eingabe abschließen und den Bildbezug prüfen.")).clicked(){
                            aktion=AktionMessung::Bild(p.ziel.clone(),ab.bild,k,(!v.veraltet).then_some(ab.uv));
                        }
                        if aktiv && !v.veraltet && !ab.ausserhalb && p.reihe.is_none_or(|r|r.werte[k].messung.is_none()) && f.text.werte[k].iter().all(|q|q.trim().is_empty())
                            && ui.add_enabled(f.vorschau.is_none(),Button::new(crate::sprache::t("Als Annahme laden"))).on_hover_text(crate::sprache::t("Leeres Feld füllen. Vor der Übernahme im Formular prüfen.")).clicked(){
                            annahme(f,ab,v.index);
                        }
                        ui.add_enabled_ui(!f.offen(),|ui|{
                            if aktiv {
                                ui.menu_button(crate::sprache::t("Zurückstellen …"),|ui|{
                                    ui.set_max_width(265.);
                                    ui.label(txt("Der Bildbefund bleibt im Bericht. Die übrigen Messungen werden separat geprüft."));
                                    let id=ui.make_persistent_id(("grund",messbuch::digest(ab)));
                                    let mut grund=ui.data_mut(|d|d.get_temp::<String>(id).unwrap_or_default());
                                    if ui.add(TextEdit::multiline(&mut grund).hint_text(crate::sprache::t("Warum passt der Beleg nicht?")).char_limit(480).desired_rows(2).desired_width(240.)).changed(){
                                        ui.data_mut(|d|d.insert_temp(id,grund.clone()));
                                    }
                                    if ui.add_enabled(!grund.trim().is_empty(),Button::new(crate::sprache::t("Mit Begründung zurückstellen"))).clicked(){
                                        match ab.zurueckstellen(m,v.index,&grund){
                                            Ok(neu)=>{
                                                aktion=AktionMessung::Bildstand(neu);
                                                ui.data_mut(|d|d.remove::<String>(id));
                                                ui.close_menu();
                                            }
                                            Err(e)=>f.fehler=e,
                                        }
                                    }
                                });
                            }else if ui.button(crate::sprache::t("Wieder berücksichtigen")).clicked(){
                                match ab.zurueckstellen(m,v.index,""){
                                    Ok(neu)=>aktion=AktionMessung::Bildstand(neu),
                                    Err(e)=>f.fehler=e,
                                }
                            }
                        });
                    });
                });
            }
        });
    aktion
}
