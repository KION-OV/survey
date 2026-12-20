//! Übergabe einer neuen Zeichnung. Bestehende PLAN-Dateien bleiben unberührt.
use super::*;
use std::path::PathBuf;

pub(super) fn programm(p: &std::path::Path) -> Result<PathBuf, String> {
    let app = p
        .canonicalize()
        .map_err(|e| format!("PLAN-Programm prüfen. {e}"))?;
    if !app.is_file()
        || !app.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
            ["kionov-plan.exe", "kionov.plan.exe"]
                .iter()
                .any(|name| name.eq_ignore_ascii_case(n))
        })
    {
        return Err("Bitte die installierte Anwendung KIONOV.plan auswählen.".into());
    }
    Ok(app)
}

#[cfg(windows)]
fn waehlen() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("KIONOV.plan auswählen")
        .add_filter("KIONOV.plan", &["exe"])
        .pick_file()
}
impl App {
    /// Ein im Gespräch vorgeschlagener Zwischenstand darf erst nach der
    /// ausdrücklichen Annahme als neue Zeichnung übergeben werden.
    pub(super) fn plan_menue(&mut self, ui: &mut Ui) {
        ui.menu_button("PLAN-Entwurf …",|ui|{
            ui.set_width(ui.ctx().screen_rect().width().min(410.)-42.);
            ui.label(title("In KIONOV.plan weiterarbeiten",16.));
            if self.platz.agent.vorschau(self.modell()).is_some(){
                ui.label(txt("Bitte zuerst den Vorschlag im Agenten übernehmen oder verwerfen.").color(WARNUNG));
                return;
            }
            let Some(m)=self.stand.modell.as_ref()else{return};
            if !m.staffeln.is_empty(){
                ui.label(txt("Versetzte Wandfüße brauchen in PLAN getrennte Zeichnungen. Sie behalten denselben Ursprung und ihre Fußbodenhöhen. An der Teilung entstehen keine zusätzlichen Wände.").color(WARNUNG));
                #[cfg(windows)]
                let mut auftrag:Option<(String,bool)>=None;
                let teile=std::iter::once("").chain(m.staffeln.iter().map(|s|s.name.as_str()));
                ScrollArea::vertical().max_height((ui.ctx().screen_rect().height()-270.).max(96.)).show(ui,|ui|{
                    for n in teile{
                        let name=if n.is_empty(){"Hauptteil"}else{n};
                        ui.separator();
                        ui.label(bold(format!("{name} · ΔZ {:+.3} {}",m.dz(n),m.einheit),14.));
                        match crate::atelier::planexport::teilmodell(m,n){
                            Ok(t)=>{
                                let offen=t.waende.iter().filter(|w|w.dicke.is_none()).count();
                                ui.label(txt(format!("{} Ebenen · {} Wände · {} Dicken offen",t.ebenen.len(),t.waende.len(),offen)));
                                match crate::atelier::planexport::zeichnung(&t){
                                    Err(e)=>{ui.label(txt(e).color(WARNUNG));}
                                    Ok(_)=>{
                                        #[cfg(windows)]
                                        ui.horizontal_wrapped(|ui|{
                                            if ui.button("Teil speichern …").clicked(){auftrag=Some((n.to_owned(),false));}
                                            if ui.button("In PLAN öffnen …").clicked(){auftrag=Some((n.to_owned(),true));}
                                        });
                                    }
                                }
                            }
                            Err(e)=>{ui.label(txt(e).color(WARNUNG));}
                        }
                    }
                });
                #[cfg(windows)]
                if let Some((teil,start))=auftrag{ui.close_menu();self.plan_export(start,Some(&teil));}
                return
            }
            let n=m.waende.iter().map(|w|w.oeffnungen.len()).sum::<usize>();
            let mit=m.waende.iter().filter(|w|w.dicke.is_some()).count();
            ui.label(txt(format!("{} Ebenen · {} Wände · {n} Öffnungen · {} Treppen",m.ebenen.len(),m.waende.len(),m.treppen.len())));
            let tore=m.waende.iter().flat_map(|w|&w.oeffnungen).filter(|o|o.art=="Tor").collect::<Vec<_>>();
            if !tore.is_empty(){
                let vereinfacht=tore.iter().filter(|o|o.plan_als_tuer).count();
                ui.label(txt(format!("Tore als Tür mit symbolischem Anschlag in PLAN zeichnen · {vereinfacht} von {} zugeordnet. Die Auswahl erfolgt je Tor unter Eigenschaften.",tore.len())).color(WARNUNG));
            }
            match crate::atelier::planexport::zeichnung(m){
                Ok(_)=>{
                    ui.label(txt("Neue Zeichnung als JSON. In PLAN als eigenes Projekt speichern. Maßkontrolle und Freigabe bleiben offen.").color(TEAL));
                    if !m.adresse.is_empty() || !m.quellen.is_empty() || m.ausbau.is_some(){
                        ui.label(txt("Belege, Ortsdaten und Darstellungsdetails bleiben in der SURVEY-Datei."));
                    }
                }
                Err(e)=>{
                    ui.label(txt(e).color(WARNUNG));
                    if mit<m.waende.len(){
                        ui.label(txt(format!("Bei {} Wänden ist die Dicke offen. Eine Wand auswählen und einen belegten Wert unter Eigenschaften ergänzen.",m.waende.len()-mit)));
                    }
                    ui.label(txt("Den Prüfbericht kannst du unter Datei speichern."));
                    return;
                }
            }
            #[cfg(windows)]
            {
                ui.separator();
                if ui.button("Zeichnung speichern …").clicked(){
                    ui.close_menu();
                    self.plan_export(false,None);
                }
                let prog=self.platz.plan_programm.clone();
                if ui.button("Speichern und in PLAN öffnen …").clicked(){
                    ui.close_menu();
                    self.plan_export(true,None);
                }
                if let Some(app)=prog{
                    ui.label(txt(app.display().to_string()));
                    if ui.small_button("Anderes Programm wählen …").clicked(){
                        if let Some(p)=waehlen(){
                            match programm(&p){
                                Ok(z)=>self.platz.plan_programm=Some(z),
                                Err(e)=>self.melden(e,true)
                            }
                        }
                    }
                } else{
                    ui.label(txt("Wähle beim ersten Öffnen die installierte KIONOV.plan.exe aus."));
                }
            }
        });
    }
    #[cfg(windows)]
    fn plan_export(&mut self, oeffnen: bool, teil: Option<&str>) {
        if self.platz.agent.vorschau(self.modell()).is_some() {
            return;
        }
        let Some(m) = self.stand.modell.as_ref() else {
            return;
        };
        let teilmodell = match teil
            .map(|n| crate::atelier::planexport::teilmodell(m, n))
            .transpose()
        {
            Ok(v) => v,
            Err(e) => {
                self.melden(e, true);
                return;
            }
        };
        let m = teilmodell.as_ref().unwrap_or(m);
        let app = if oeffnen {
            let Some(p) = self.platz.plan_programm.clone().or_else(waehlen) else {
                return;
            };
            match programm(&p) {
                Ok(z) => {
                    self.platz.plan_programm = Some(z.clone());
                    Some(z)
                }
                Err(e) => {
                    self.platz.plan_programm = None;
                    self.melden(e, true);
                    return;
                }
            }
        } else {
            None
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title("Neue PLAN-Zeichnung · freie Datei wählen")
            .add_filter("PLAN-Zeichnung", &["json"])
            .set_file_name("Bestand-Entwurf.json")
            .save_file()
        else {
            return;
        };
        let ergebnis = crate::atelier::planexport::speichern(&path, m);
        let info = match ergebnis {
            Ok(s) => s,
            Err(e) => {
                self.melden(e, true);
                return;
            }
        };
        let Some(exe) = app else {
            self.melden(info, false);
            return;
        };
        let mut cmd = std::process::Command::new(&exe);
        if let Some(dir) = exe.parent() {
            cmd.current_dir(dir);
        }
        use std::os::windows::process::CommandExt;
        // Nur das Fenster von PLAN. Kein Shell-Befehl und keine Zusatzargumente aus Projektdaten.
        cmd.creation_flags(0x08000000);
        match cmd.arg(&path).spawn() {
            Ok(mut kind) => {
                std::thread::spawn(move || {
                    let _ = kind.wait();
                });
                self.melden("Zeichnung gespeichert. PLAN wurde zum Öffnen gestartet. Bitte dort den Entwurf prüfen und als Projekt speichern.",false);
            }
            Err(e) => self.melden(
                format!(
                    "{} gespeichert. PLAN konnte nicht starten. {e}",
                    path.display()
                ),
                true,
            ),
        }
    }
}
