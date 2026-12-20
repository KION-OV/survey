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
            let n=m.waende.iter().map(|w|w.oeffnungen.len()).sum::<usize>();
            let mit=m.waende.iter().filter(|w|w.dicke.is_some()).count();
            ui.label(txt(format!("{} Ebenen · {} Wände · {n} Öffnungen · {} Treppen",m.ebenen.len(),m.waende.len(),m.treppen.len())));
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
                    self.plan_export(false);
                }
                let prog=self.platz.plan_programm.clone();
                if ui.button("Speichern und in PLAN öffnen …").clicked(){
                    ui.close_menu();
                    self.plan_export(true);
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
    fn plan_export(&mut self, oeffnen: bool) {
        if self.platz.agent.vorschau(self.modell()).is_some() {
            return;
        }
        let Some(m) = self.stand.modell.as_ref() else {
            return;
        };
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
