use super::*;
use crate::atelier::durchgang::bereich;
use crate::atelier::zuordnung::{gleich, umsetzen, Wechsel};

#[derive(Default)]
pub(super) struct Editor {
    wechsel: Wechsel,
    projekt: String,
    vorschau: Option<(Modell, Modell)>,
    fehler: String,
}
impl Editor {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        m: &mut Modell,
        b: &mut Blatt,
        k: usize,
        j: usize,
        edit: bool,
    ) -> bool {
        let Some((w, o)) = m
            .waende
            .get(k)
            .and_then(|w| Some((w, w.oeffnungen.get(j)?)))
        else {
            return false;
        };
        let alt = &self.wechsel;
        if self.projekt != m.id || alt.id != o.id || alt.von != w.id {
            *self = Self {
                projekt: m.id.clone(),
                wechsel: Wechsel {
                    id: o.id.clone(),
                    von: w.id.clone(),
                    ..Default::default()
                },
                ..Default::default()
            };
        }
        for u in m.zuordnungen.iter().filter(|v| v.nachher == o.id) {
            ui.collapsing(
                format!(
                    "{} · {} → {}{}",
                    u.vorher.id,
                    u.von,
                    u.nach,
                    if u.weiter_in.is_empty() {
                        String::new()
                    } else {
                        format!(" + {}", u.weiter_in)
                    }
                ),
                |ui| {
                    ui.label(txt(&u.beleg));
                    if u.zusammengefasst {
                        ui.label(txt(crate::sprache::satz!(
                            "Als gemeinsames Feld {} geführt",
                            u.nachher
                        )));
                    }
                    if let Some((a, z)) = u.vorher_z.zip(u.nachher_z) {
                        ui.label(txt(crate::sprache::satz!(
                            "Unterkante bei Änderung {a:+.3} → {z:+.3} {}",
                            u.einheit
                        )));
                    }
                },
            );
        }
        if !o.weiter_in.is_empty() {
            ui.label(
                bold(
                    crate::sprache::satz!("Durchgehend bis Wand {}", o.weiter_in),
                    13.,
                )
                .color(TEAL),
            );
            ui.label(
                txt("Eine Öffnung über zwei Geschosse. Den Anschluss der Decke vor Ort klären.")
                    .color(WARNUNG),
            );
        }
        if !edit
            || w.fixiert
            || !m
                .waende
                .iter()
                .any(|a| gleich(w, a) || bereich(w, o, a).is_some())
        {
            return false;
        }
        let mut übernehmen = false;
        ui.collapsing(crate::sprache::t("Geschoss oder Zwischenpodest"),|ui|{
            let v=&mut self.wechsel;
            let alt=v.clone();
            ComboBox::from_id_salt("oeffnungsziel").selected_text(if v.nach.is_empty(){crate::sprache::t("Zielwand auswählen")}else{&v.nach}).show_ui(ui,|ui|{
                ui.selectable_value(&mut v.nach,w.id.clone(),crate::sprache::satz!("{} · Anschluss nach oben",w.id));
                for a in m.waende.iter().filter(|a|gleich(w,a)){
                    ui.selectable_value(&mut v.nach,a.id.clone(),format!("{} · {}",a.id,m.ebenen[a.ebene].name));
                }
            });
            if v.nach!=alt.nach{v.doppelt_mit=None;v.bruestung=None;v.hoehe=None;v.weiter_in=None;
                if v.nach==w.id{
                    v.bruestung=o.bruestung;
                    v.hoehe=o.hoehe;
                    v.weiter_in=Some(o.weiter_in.clone());
                }else if !o.weiter_in.is_empty(){
                    v.weiter_in=Some(String::new());
                }
            }
            if let Some(a)=m.waende.iter().find(|a|a.id==v.nach){
                if v.nach!=w.id && o.weiter_in.is_empty(){
                    ui.selectable_value(&mut v.doppelt_mit,None,crate::sprache::t("Eigene Öffnung an der Zielwand"));
                    for ziel in a.oeffnungen.iter().filter(|q|q.art==o.art) {
                        if ui.selectable_value(&mut v.doppelt_mit,Some(ziel.id.clone()),crate::sprache::satz!("Doppelten Ansatz mit {} zusammenfassen",ziel.id)).clicked(){
                            v.bruestung=None;v.hoehe=None;v.weiter_in=None;
                        }
                    }
                }
                if v.doppelt_mit.is_none(){
                    let mut lage=o.clone();
                    if crate::atelier::dist(w.a,a.b)<1e-5{lage.ab=a.laenge()-o.ab-o.breite;}
                    let oben=m.waende.iter().filter(|n|!n.fixiert && bereich(a,&lage,n).is_some()).collect::<Vec<_>>();
                    if !oben.is_empty()||v.weiter_in.is_some(){
                        let label=v.weiter_in.as_deref().filter(|s|!s.is_empty()).unwrap_or(crate::sprache::t("Innerhalb der Wand"));
                        ComboBox::from_id_salt("weiternachoben").selected_text(label).show_ui(ui,|ui|{
                            let aus=if w.id==v.nach||!o.weiter_in.is_empty(){Some(String::new())}else{None};
                            ui.selectable_value(&mut v.weiter_in,aus,crate::sprache::t("Innerhalb der Wand"));
                            for n in oben{
                                ui.selectable_value(&mut v.weiter_in,Some(n.id.clone()),crate::sprache::satz!("Weiter in {} · {}",n.id,m.ebenen[n.ebene].name));
                            }
                        });
                    }
                    Grid::new("oeffnung_bezug").show(ui,|ui|{
                        feld(ui,"Neue Schwelle / Brüstung",&mut v.bruestung);
                        feld(ui,"Gesamthöhe",&mut v.hoehe);
                    });
                    if let Some(z)=v.bruestung.zip(m.wandfuss(a)).map(|(h,f)|f+h){
                        ui.label(txt(crate::sprache::satz!("Neue Unterkante {z:+.3} {}",m.einheit)));
                        if let Some(h)=v.hoehe.or(o.hoehe){ui.label(txt(crate::sprache::satz!("Sturz {:+.3} {}",z+h,m.einheit)));}
                    }
                }else{ui.label(txt("Das Ziel bleibt aktiv. Die bisherige Öffnung bleibt mit Maßen und Herkunft im Nachweis.").color(WARNUNG));}
            }
            ui.add(TextEdit::multiline(&mut v.beleg).desired_rows(2).hint_text(crate::sprache::t("Beleg und Unsicherheit der Korrektur")));
            if *v!=alt || self.vorschau.as_ref().is_some_and(|(basis,_)|basis!=m){
                self.vorschau=None;
                self.fehler.clear();
            }
            if ui.button(crate::sprache::t("Zuordnung prüfen")).clicked(){
                let mut neu=m.clone();
                match umsetzen(&mut neu,vec![v.clone()]){
                    Ok(())=>self.vorschau=Some((m.clone(),neu)),
                    Err(e)=>{self.vorschau=None;self.fehler=e;},
                }
            }
            if !self.fehler.is_empty(){ui.label(txt(&self.fehler).color(WARNUNG));}
            if let Some((_,neu))=&self.vorschau {
                let x=neu.zuordnungen.last().unwrap();
                ui.label(bold(crate::sprache::satz!("{} an {} → {} an {}",x.vorher.id,x.von,x.nachher,x.nach),13.));
                if !x.weiter_in.is_empty(){ui.label(txt(crate::sprache::satz!("Sturz in {}. Der Deckenanschluss ist noch zu prüfen.",x.weiter_in)).color(WARNUNG));}
                if primary(ui,crate::sprache::t("Geprüfte Zuordnung übernehmen")).clicked(){übernehmen=true;}
            }
        });
        if übernehmen {
            *m = self.vorschau.take().unwrap().1;
            let x = m.zuordnungen.last().unwrap();
            let index = m.waende.iter().position(|w| w.id == x.nach).unwrap();
            let w = &m.waende[index];
            b.ebene(w.ebene);
            b.wahl(
                Some(index),
                w.oeffnungen.iter().position(|o| o.id == x.nachher),
            );
            *self = Default::default();
        }
        übernehmen
    }
}
