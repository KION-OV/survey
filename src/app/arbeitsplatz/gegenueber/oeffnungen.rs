use super::*;
use crate::atelier::abgleich::{self, Abgleich, Objekt};

pub(super) struct Auswahl {
    stand: Option<Abgleich>,
    ebenen: Option<[usize; 2]>,
    radius: f64,
    fehler: String,
    info: String,
}
impl Default for Auswahl {
    fn default() -> Self {
        Self {
            stand: None,
            ebenen: None,
            radius: 1.,
            fehler: String::new(),
            info: String::new(),
        }
    }
}
fn markieren(b: &mut Blatt, o: Option<&Objekt>, k: usize) {
    b.ebene = k;
    b.wahl(o.map(|v| v.wand), o.map(|v| v.index));
}
impl Auswahl {
    pub(super) fn menue(
        &mut self,
        ui: &mut Ui,
        a: &Modell,
        b: &Modell,
        links: &mut Blatt,
        rechts: &mut Blatt,
    ) -> bool {
        let mut gewaehlt = false;
        ui.menu_button("Öffnungen",|ui|{
            ui.set_width((ui.ctx().screen_rect().width()-110.).clamp(265.,505.));
            ui.label(title("Öffnungen vergleichen",16.));
            let vorher=self.ebenen;
            let radius=self.radius;
            let mut ebenen=self.ebenen.unwrap_or([links.ebene,rechts.ebene]);
            for (ix,m) in [a,b].into_iter().enumerate(){
                ui.horizontal(|ui|{
                    ui.label(txt(if ix==0{"Links"}else{"Rechts"}));
                    ComboBox::from_id_salt(("vergleichsgeschoss",ix)).width(ui.available_width()-12.)
                        .selected_text(&m.ebenen[ebenen[ix]].name).show_ui(ui,|ui|{
                        for(k,e) in m.ebenen.iter().enumerate(){
                            ui.selectable_value(&mut ebenen[ix],k,&e.name);
                        }
                    });
                });
            }
            ui.horizontal_wrapped(|ui|{
                ui.label(txt("Suchradius"));
                ui.add(DragValue::new(&mut self.radius).speed(0.01).range(0.02..=5.).suffix(" m"));
                ui.label(txt("Achsabweichung bis 15°"));
            });
            if vorher!=Some(ebenen)||radius!=self.radius{
                self.ebenen=Some(ebenen);
                self.info.clear();
                self.fehler.clear();
                self.stand=match abgleich::vergleichen(a,b,ebenen,self.radius){
                    Ok(r)=>Some(r),Err(e)=>{self.fehler=e.into();None}
                };
            }
            if let Some(r)=&self.stand{
                let median=r.median_horizontal_m.map_or("offen".into(),|v|format!("{v:.2} m"));
                ui.label(bold(format!("{} mögliche Paare · Median {median}",r.paare.len()),13.).color(TEAL));
                ui.label(txt(format!("Ohne eindeutiges Gegenstück bleiben links {} und rechts {} Öffnungen.",r.links.len(),r.rechts.len())));
                ui.label(txt("Nur horizontale Lage im ausgewählten Geschosspaar. Beide Seiten müssen genau einen Kandidaten haben. Keine Maßkontrolle."));
                let mut auswahl=None;
                ScrollArea::vertical().max_height((ui.ctx().screen_rect().height()-425.).clamp(86.,296.)).show(ui,|ui|{
                    for q in &r.paare{
                        let l=&q.links;let r=&q.rechts;
                        let text=format!("{} {}   ↔   {} {}    ·    {:.2} m    ·    Breite {:+.2} m",l.art,l.id,r.art,r.id,q.horizontal_m,q.breitenunterschied_m);
                        if ui.selectable_label(false,text).on_hover_text("Beide markieren · Abstand der Mitten und Breite rechts minus links").clicked(){
                            auswahl=Some((Some(l),Some(r)));
                        }
                    }
                    for (i,d) in [&r.links,&r.rechts].into_iter().enumerate(){
                        for q in d{
                            let text=format!("{} · {} {}    ·    {}",if i==0{"Links"}else{"Rechts"},q.objekt.art,q.objekt.id,if q.kandidaten==0{"kein Treffer"}else{"mehrdeutig"});
                            if ui.selectable_label(false,txt(text).color(WARNUNG)).clicked(){
                                auswahl=Some(if i==0{(Some(&q.objekt),None)}else{(None,Some(&q.objekt))});
                            }
                        }
                    }
                });
                if let Some((l,r))=auswahl{
                    markieren(links,l,ebenen[0]);markieren(rechts,r,ebenen[1]);
                    gewaehlt=true;
                    ui.close_menu();
                }
                #[cfg(windows)]
                if ui.button("Vergleich dieses Geschosspaars speichern …").clicked(){
                    if let Some(path)=rfd::FileDialog::new().set_title("Neue Vergleichsdatei")
                        .add_filter("JSON",&["json"]).set_file_name("Oeffnungsvergleich.json").save_file(){
                        match abgleich::speichern(a,b,&[ebenen],self.radius,&path){
                            Ok(())=>{self.info="Vergleich gesichert.".into();self.fehler.clear();}
                            Err(e)=>{self.fehler=e;self.info.clear();}
                        }
                    }
                }
            }
            if !self.fehler.is_empty(){ui.label(txt(&self.fehler).color(WARNUNG));}
            if !self.info.is_empty(){ui.label(txt(&self.info).color(TEAL));}
        });
        gewaehlt
    }
}
