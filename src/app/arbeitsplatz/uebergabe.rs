//! Übergabe einer neuen Zeichnung. Bestehende PLAN-Dateien bleiben unberührt.
use super::*;
use std::path::PathBuf;

pub(super) fn programm(p: &std::path::Path) -> Result<PathBuf, String> {
    #[cfg(target_os = "macos")]
    let bundle;
    #[cfg(target_os = "macos")]
    let p = if p
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case("KIONOV.plan.app"))
    {
        let bin = p.join("Contents/MacOS");
        bundle = ["KIONOV.plan", "kionov-plan"]
            .into_iter()
            .map(|name| bin.join(name))
            .find(|f| f.is_file())
            .ok_or("Im PLAN-Paket fehlt das Programm.")?;
        bundle.as_path()
    } else {
        p
    };
    let app = p
        .canonicalize()
        .map_err(|e| format!("PLAN-Programm prüfen. {e}"))?;
    if !app.is_file()
        || !app.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
            let namen = if cfg!(windows) {
                ["kionov-plan.exe", "kionov.plan.exe"]
            } else {
                ["kionov-plan", "kionov.plan"]
            };
            namen.iter().any(|name| name.eq_ignore_ascii_case(n))
        })
    {
        return Err("Bitte die installierte Anwendung KIONOV.plan auswählen.".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if app
            .metadata()
            .map_err(|e| e.to_string())?
            .permissions()
            .mode()
            & 0o111
            == 0
        {
            return Err("Diese PLAN-Datei ist nicht ausführbar.".into());
        }
    }
    Ok(app)
}

fn waehlen() -> Option<PathBuf> {
    let dialog = rfd::FileDialog::new().set_title(crate::sprache::t("KIONOV.plan auswählen"));
    #[cfg(windows)]
    let dialog = dialog.add_filter("KIONOV.plan", &["exe"]);
    dialog.pick_file()
}
impl App {
    /// Ein im Gespräch vorgeschlagener Zwischenstand darf erst nach der
    /// ausdrücklichen Annahme als neue Zeichnung übergeben werden.
    pub(in crate::app) fn plan_menue(&mut self, ui: &mut Ui) {
        ui.menu_button(crate::sprache::t("PLAN-Entwurf …"),|ui|{
            ui.set_width(ui.ctx().screen_rect().width().min(410.)-42.);
            ui.label(title("In KIONOV.plan weiterarbeiten",16.));
            if self.messplatz.offen(){
                ui.label(txt("Die offene Messung zuerst prüfen oder verwerfen.").color(WARNUNG));
                if ui.button(crate::sprache::t("Zum Messbuch")).clicked(){ui.close_menu();self.weg(Seite::Pruefung);}
                return;
            }
            if self.platz.agent.vorschau(self.modell()).is_some(){
                ui.label(txt("Bitte zuerst den Vorschlag im Agenten übernehmen oder verwerfen.").color(WARNUNG));
                return;
            }
            if let Some(app)=self.platz.plan_programm.clone(){
                if ui.small_button(crate::sprache::t("Anderes PLAN-Programm wählen …")).on_hover_text(app.display().to_string()).clicked(){
                    if let Some(p)=waehlen(){
                        match programm(&p){
                            Ok(z)=>self.platz.plan_programm=Some(z),
                            Err(e)=>self.melden(e,true)
                        }
                    }
                }
            }else{
                ui.label(txt("Beim ersten Öffnen die installierte Anwendung KIONOV.plan auswählen."));
            }
            let Some(m)=self.stand.modell.as_ref()else{return};
            {
                let offen=m.waende.iter().filter(|w|w.dicke.is_none()).count();
                let fehlt=m.waende.iter().filter(|w|w.dicke.is_none()&&m.ausbau.as_ref().and_then(|a|a.stil(&w.id,"Wand",w.ebene).tiefe).is_none_or(|t|t<0.001)).count();
                let umgebung=m.lage.is_some()&&crate::atelier::raum::relief::Umgebung::vorhanden(m);
                ui.label(bold("Gemeinsames 3D-Modell",14.));
                ui.label(txt("Bearbeitbare Profile, Halbgeschosse, Öffnungen, Balkone und Dächer. Separate Grundrisse für die Wandwerkzeuge. Keine Freigabe."));
                if umgebung{
                    let mut ein=!self.platz.plan_ohne_umgebung;
                    if ui.checkbox(&mut ein,crate::sprache::t("Gelände und Nachbarn mitnehmen")).changed(){self.platz.plan_ohne_umgebung=!ein;}
                    if ein && m.lage.as_ref().is_some_and(|l|l.hoehenbezug.is_none()){
                        ui.label(txt("Höhenbezug vorläufig aus dem Dachvergleich.").color(WARNUNG));
                    }
                }else{ui.label(txt("Ohne Umgebung · Lage und Höhenraster fehlen."));}
                if offen>0{
                    ui.label(txt(crate::sprache::satz!("{offen} Wanddicken offen. Für diese Wände ist nur eine Ansicht mit eingetragener Sichttiefe möglich.")).color(WARNUNG));
                }
                if fehlt>0{
                    ui.label(txt(crate::sprache::satz!("Bei {fehlt} Wänden fehlt die Sichttiefe. In den Projekteigenschaften unter Farben und Gebäudehülle ergänzen.")).color(WARNUNG));
                    if ui.small_button(crate::sprache::t("Projekteigenschaften öffnen …")).clicked(){
                        ui.close_menu();
                        self.platz.blatt.wahl(None,None);
                        self.platz.panel=Panel::Eigenschaften;
                        return;
                    }
                }
                if m.einheit!="m"{
                    ui.label(txt("Modell zuerst mit einem belegten Referenzmaß skalieren.").color(WARNUNG));
                }
                ui.checkbox(&mut self.platz.plan_optik,crate::sprache::t("Auch Ansichtsmaße verwenden")).on_hover_text(crate::sprache::t("Verwendet vorhandene grafische Wandtiefen und Zwischenräume der Geschosse ausschließlich für einen unbestätigten Entwurf. Die Messdaten bleiben unverändert."));
                let ok=fehlt==0 && (offen==0||self.platz.plan_optik)&&m.einheit=="m"&&!m.waende.is_empty();
                let mut start=None;
                ui.horizontal_wrapped(|ui|{
                    if ui.add_enabled(ok,Button::new(crate::sprache::t("3D-Paket speichern …"))).clicked(){start=Some(false);}
                    if ui.add_enabled(ok,Button::new(crate::sprache::t("In PLAN öffnen …"))).clicked(){start=Some(true);}
                });
                if let Some(start)=start{
                    ui.close_menu();self.plan_export(start,None,Some((self.platz.plan_optik,umgebung&&!self.platz.plan_ohne_umgebung)));return
                }
                ui.separator();
                ui.label(bold("Klassische Bauteilzeichnung",14.));
            }
            if !m.staffeln.is_empty(){
                ui.label(txt("Für klassische Wände jeden Teil einzeln übergeben. Im 3D-Paket bleiben alle Teile zusammen.").color(WARNUNG));
                let mut auftrag:Option<(String,bool)>=None;
                let teile=std::iter::once("").chain(m.staffeln.iter().map(|s|s.name.as_str()));
                ScrollArea::vertical().max_height((ui.ctx().screen_rect().height()-460.).max(96.)).show(ui,|ui|{
                    for n in teile{
                        let name=if n.is_empty(){"Hauptteil"}else{n};
                        ui.separator();
                        ui.label(bold(format!("{name} · ΔZ {:+.3} {}",m.dz(n),m.einheit),14.));
                        match crate::atelier::planexport::teilmodell(m,n){
                            Ok(t)=>{
                                let offen=t.waende.iter().filter(|w|w.dicke.is_none()).count();
                                ui.label(txt(crate::sprache::satz!("{} Ebenen · {} Wände · {} Dicken offen",t.ebenen.len(),t.waende.len(),offen)));
                                match crate::atelier::planexport::zeichnung(&t){
                                    Err(e)=>{ui.label(txt(e).color(WARNUNG));}
                                    Ok(_)=>{
                                        ui.horizontal_wrapped(|ui|{
                                            if ui.button(crate::sprache::t("Teil speichern …")).clicked(){auftrag=Some((n.to_owned(),false));}
                                            if ui.button(crate::sprache::t("In PLAN öffnen …")).clicked(){auftrag=Some((n.to_owned(),true));}
                                        });
                                    }
                                }
                            }
                            Err(e)=>{ui.label(txt(e).color(WARNUNG));}
                        }
                    }
                });
                if let Some((teil,start))=auftrag{ui.close_menu();self.plan_export(start,Some(&teil),None);}
                return
            }
            let n=m.waende.iter().map(|w|w.oeffnungen.len()).sum::<usize>();
            let mit=m.waende.iter().filter(|w|w.dicke.is_some()).count();
            ui.label(txt(crate::sprache::satz!("{} Ebenen · {} Wände · {n} Öffnungen · {} Treppen",m.ebenen.len(),m.waende.len(),m.treppen.len())));
            let tore=m.waende.iter().flat_map(|w|&w.oeffnungen).filter(|o|o.art=="Tor").collect::<Vec<_>>();
            if !tore.is_empty(){
                let vereinfacht=tore.iter().filter(|o|o.plan_als_tuer).count();
                ui.label(txt(crate::sprache::satz!("Tore als Tür mit symbolischem Anschlag in PLAN zeichnen · {vereinfacht} von {} zugeordnet. Die Auswahl erfolgt je Tor unter Eigenschaften.",tore.len())).color(WARNUNG));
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
                        ui.label(txt(crate::sprache::satz!("Bei {} Wänden ist die Dicke offen. Eine Wand auswählen und einen belegten Wert unter Eigenschaften ergänzen.",m.waende.len()-mit)));
                    }
                    ui.label(txt("Den Prüfbericht kannst du unter Datei speichern."));
                    return;
                }
            }
            {
                ui.separator();
                if ui.button(crate::sprache::t("Zeichnung speichern …")).clicked(){
                    ui.close_menu();
                    self.plan_export(false,None,None);
                }
                if ui.button(crate::sprache::t("Speichern und in PLAN öffnen …")).clicked(){
                    ui.close_menu();
                    self.plan_export(true,None,None);
                }

            }
        });
    }
    fn plan_export(&mut self, oeffnen: bool, teil: Option<&str>, paket: Option<(bool, bool)>) {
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
        let survey = &self.stand.fach.survey;
        let belege = if let Some(teil) = &teilmodell {
            teil.waende
                .iter()
                .try_for_each(|w| survey.zeichnungsbelege(m, Some(&w.id)))
        } else {
            survey.zeichnungsbelege(m, None)
        };
        if let Err(e) = belege {
            self.melden(e, true);
            return;
        }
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
            .set_title(crate::sprache::t(
                "Neue PLAN-Zeichnung · freie Datei wählen",
            ))
            .add_filter(crate::sprache::t("PLAN-Zeichnung"), &["json"])
            .set_file_name(if paket.is_some() {
                "Bestand-3D.json"
            } else {
                "Bestand-Entwurf.json"
            })
            .save_file()
        else {
            return;
        };
        let ergebnis = match paket {
            Some((optik, umgebung)) => {
                crate::atelier::planexport::paket_speichern(&path, m, optik, umgebung)
            }
            None => crate::atelier::planexport::speichern(&path, m),
        };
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
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        match cmd.arg(&path).spawn() {
            Ok(mut kind) => {
                std::thread::spawn(move || {
                    let _ = kind.wait();
                });
                self.melden(crate::sprache::t("Zeichnung gespeichert. PLAN wurde zum Öffnen gestartet. Bitte dort den Entwurf prüfen und als Projekt speichern."),false);
            }
            Err(e) => self.melden(
                crate::sprache::satz!(
                    "{} gespeichert. PLAN konnte nicht starten. {e}",
                    path.display()
                ),
                true,
            ),
        }
    }
}
