//! Prüfung am Bauteil. Nicht bestätigte Eingaben bleiben an ihr Ziel gebunden.
//! Weder Wechsel der Auswahl noch Speichern dürfen sie still verwerfen.
mod bildmass;
mod strecke;
use super::*;
use crate::atelier::{
    messbuch::{self, Beleg, Index, Methode, Pruefung, Reihe, Status, Werte, Ziel},
    zeichnung::Sicht,
    Modell,
};
type R<T> = Result<T, String>;

#[derive(Default, Clone, PartialEq)]
struct Eingabe {
    mobil: Option<messbuch::Mobilbezug>,
    standard: Belegform,
    einzel: Vec<Option<Belegform>>,
    werte: Vec<[String; 2]>,
    setzen: Vec<bool>,
}
#[derive(Default, Clone, PartialEq)]
struct Belegform {
    methode: Methode,
    quelle: String,
    kontrolle: String,
    notiz: String,
    mm: [String; 3],
}
fn dez(v: Option<f64>) -> String {
    v.map(|v| v.to_string().replace('.', crate::sprache::dezimal()))
        .unwrap_or_default()
}
fn mass(v: Option<f64>) -> String {
    v.map(|v| format!("{v:.3}").replace('.', crate::sprache::dezimal()))
        .unwrap_or_else(|| "offen".into())
}
pub(super) fn wert(s: &str, feld: &str) -> R<Option<f64>> {
    if s.trim().is_empty() {
        return Ok(None);
    }
    s.trim().replace(',',".").parse::<f64>().ok().filter(|v|v.is_finite())
        .map(Some).ok_or_else(||format!("{feld} · „{s}“ ist keine Zahl. Einen Dezimalwert eintragen oder das Feld leer lassen."))
}
impl Belegform {
    fn aus(l: &Beleg) -> Self {
        Self {
            methode: l.methode,
            quelle: l.quelle.clone(),
            kontrolle: l.kontrolle.clone(),
            notiz: l.notiz.clone(),
            mm: [l.genauigkeit_mm, l.kontrollgenauigkeit_mm, l.grenze_mm].map(dez),
        }
    }
    fn lesen(&self) -> R<Beleg> {
        Ok(Beleg {
            methode: self.methode,
            quelle: self.quelle.trim().into(),
            kontrolle: self.kontrolle.trim().into(),
            genauigkeit_mm: wert(&self.mm[0], "Messunsicherheit")?,
            kontrollgenauigkeit_mm: wert(&self.mm[1], "Unsicherheit der Kontrolle")?,
            grenze_mm: wert(&self.mm[2], "Prüfgrenze")?,
            notiz: self.notiz.trim().into(),
        })
    }
}
impl Eingabe {
    fn neu(p: &Pruefung<'_>) -> Self {
        let n = p.werte.len();
        let mut b = Self {
            werte: vec![Default::default(); n],
            setzen: vec![false; n],
            ..Default::default()
        };
        if let Some(r) = p.reihe {
            b.mobil = r.mobil.clone();
            b.standard = Belegform::aus(&r.beleg);
            b.einzel = r
                .einzel
                .iter()
                .map(|b| b.as_ref().map(Belegform::aus))
                .collect();
            for (dst, src) in b.werte.iter_mut().zip(&r.werte) {
                *dst = [dez(src.messung), dez(src.kontrolle)];
            }
        }
        b
    }
    fn vorschlag(&self, m: &Modell, z: &Ziel) -> R<Modell> {
        let werte = self
            .werte
            .iter()
            .zip(z.namen())
            .map(|([x, y], name)| {
                Ok(Werte {
                    messung: wert(x, name)?,
                    kontrolle: wert(y, name)?,
                })
            })
            .collect::<R<Vec<_>>>()?;
        let beleg = self.standard.lesen()?;
        if self.einzel.iter().all(Option::is_none) {
            return messbuch::entwurf(m, z, beleg, werte, &self.setzen);
        }
        let einzel = self
            .einzel
            .iter()
            .map(|b| b.as_ref().map(Belegform::lesen).transpose())
            .collect::<R<Vec<_>>>()?;
        let mut neu = messbuch::entwurf_einzeln(m, z, beleg, einzel, werte, &self.setzen)?;
        if let Some(t) = &self.mobil {
            if t.veraltet {
                return Err("Veraltete Mobilmessung. Neues Messpaar laden.".into());
            }
            neu.messbuch
                .reihen
                .last_mut()
                .ok_or("Messung fehlt.")?
                .mobil = Some(t.clone());
            neu.pruefen()?;
        }
        Ok(neu)
    }
}
struct Entwurf {
    basis: String,
    modell: Box<Modell>,
}
struct Formular {
    ziel: Ziel,
    original: Eingabe,
    text: Eingabe,
    basis: String,
    vorschau: Option<Entwurf>,
    fehler: String,
    bezug_offen: bool,
    bezug_geprueft: bool,
}
impl Formular {
    fn offen(&self) -> bool {
        self.text != self.original || self.vorschau.is_some()
    }
    fn neu(m: &Modell, p: &Pruefung<'_>) -> Self {
        let text = Eingabe::neu(p);
        Self {
            ziel: p.ziel.clone(),
            original: text.clone(),
            text,
            basis: messbuch::digest(m),
            vorschau: None,
            fehler: String::new(),
            bezug_offen: p.status.contains(&Status::Veraendert),
            bezug_geprueft: false,
        }
    }
    fn pruefen(&mut self, m: &Modell) -> R<()> {
        if self.basis != messbuch::digest(m) {
            return Err("Seit Beginn der Eingabe hat sich der Entwurf geändert. Bitte den aktuellen Stand laden und am Bauteil neu prüfen.".into());
        }
        if self.bezug_offen && !self.bezug_geprueft {
            return Err(
                "Bitte zuerst Lage und Bezug der Messwerte am aktuellen Bauteil prüfen.".into(),
            );
        }
        self.vorschau = Some(Entwurf {
            basis: self.basis.clone(),
            modell: Box::new(self.text.vorschlag(m, &self.ziel)?),
        });
        Ok(())
    }
    fn bestaetigen(&mut self, m: &Modell) -> R<Modell> {
        let v = self.vorschau.take().ok_or("Erst die Vorschau prüfen.")?;
        if v.basis != messbuch::digest(m) {
            return Err("Die Zeichnung hat sich seit der Vorschau geändert. Erneut prüfen.".into());
        }
        v.modell.pruefen()?;
        v.modell.schutz_oben(m)?;
        Ok(*v.modell)
    }
}
#[derive(Default, PartialEq, Clone, Copy)]
enum Filter {
    #[default]
    Alle,
    Offen,
    Abweichung,
    Geprueft,
    Fenster,
    Dicke,
    Lage,
    Strecken,
}
impl Filter {
    fn text(self) -> &'static str {
        match self {
            Self::Alle => "Alle Bauteile",
            Self::Offen => "Offene Maße",
            Self::Geprueft => "Geprüft",
            Self::Abweichung => "Abweichung oder Änderung",
            Self::Fenster => "Öffnungen",
            Self::Dicke => "Wanddicken",
            Self::Lage => "Vorderkanten",
            Self::Strecken => "Prüfstrecken",
        }
    }
    fn passt(self, e: &Pruefung<'_>) -> bool {
        match self {
            Self::Alle => true,
            Self::Offen => e.stand() != Status::Geprueft,
            Self::Geprueft => e.stand() == Status::Geprueft,
            Self::Abweichung => matches!(e.stand(), Status::Konflikt | Status::Veraendert),
            Self::Fenster => matches!(e.ziel, Ziel::Oeffnung(..)),
            Self::Dicke => matches!(e.ziel, Ziel::Dicke(_)),
            Self::Lage => matches!(e.ziel, Ziel::Lage(_)),
            Self::Strecken => matches!(e.ziel, Ziel::Strecke(_)),
        }
    }
}
#[derive(Default)]
pub(super) struct Platz {
    ziel: Option<Ziel>,
    formular: Option<Formular>,
    filter: Filter,
    suche: String,
    liste: bool,
    positionieren: bool,
    wunsch: Option<Ziel>,
    strecke: Option<strecke::Auswahl>,
}
impl Platz {
    #[cfg(test)]
    pub(super) fn gewaehlt(&self) -> Option<&Ziel> {
        self.ziel.as_ref()
    }
    pub(super) fn offen(&self) -> bool {
        self.formular.as_ref().is_some_and(Formular::offen)
    }
    pub(super) fn aktualisieren(&mut self) {
        if !self.offen() {
            self.formular = None;
            self.wunsch = None;
        }
    }
    fn waehlen(&mut self, z: Ziel) {
        if self.offen() {
            if self.ziel.as_ref() != Some(&z) {
                self.wunsch = Some(z)
            }
            return;
        }
        self.aktualisieren();
        self.strecke = None;
        self.ziel = Some(z);
        self.positionieren = true;
        self.liste = false;
    }
}
pub(super) fn farbe(s: Status) -> Color32 {
    match s {
        Status::Konflikt | Status::Veraendert => RED,
        Status::Geprueft => GUT,
        Status::Unbelegt => SUB,
        _ => WARNUNG,
    }
}
enum AktionMessung {
    Nichts,
    Ansehen(Ziel, Sicht),
    Laden(Ziel),
    Bild(Ziel, usize, usize, Option<[crate::atelier::Punkt; 2]>),
    Bildstand(Modell),
    Speichern(Modell, Ziel),
    Bericht,
}
fn eintrag(ui: &mut Ui, label: &str, v: &mut String, breite: f32, hint: &str) {
    ui.vertical(|ui| {
        ui.label(txt(label));
        ui.add(
            TextEdit::singleline(v)
                .hint_text(crate::sprache::t(hint))
                .desired_width(breite)
                .char_limit(240),
        );
    });
}
fn tabelle(ui: &mut Ui, b: &mut Eingabe, p: &Pruefung<'_>, kurz: bool) {
    let platz = ui.available_width();
    let w = if platz > 700. {
        98.
    } else if platz >= 535. {
        76.
    } else {
        63.
    };
    Grid::new(("evidenz", p.ziel.titel()))
        .striped(true)
        .spacing(vec2(9., 6.))
        .min_col_width(10.)
        .show(ui, |ui| {
            for k in ["Maß in m", "Modell", "Messung", "Kontrolle", "Setzen"] {
                ui.label(txt(k));
            }
            if !kurz {
                ui.label(txt(
                    if crate::sprache::aktiv() == crate::sprache::Sprache::De {
                        crate::sprache::t("Stand")
                    } else {
                        crate::sprache::t("Prüfstatus")
                    },
                ));
            }
            ui.end_row();
            for (k, name) in p.ziel.namen().iter().enumerate() {
                let status = p.status[k];
                ui.label(RichText::new(crate::sprache::t(name)).color(if kurz {
                    farbe(status)
                } else {
                    INK
                }))
                .on_hover_text(crate::sprache::t(status.schritt()));
                ui.label(mass(p.werte[k])).on_hover_text(dez(p.werte[k]));
                for j in 0..2 {
                    let s = &mut b.werte[k][j];
                    let falsch = wert(s, name).is_err();
                    let mut t = TextEdit::singleline(s)
                        .desired_width(w)
                        .hint_text("–")
                        .char_limit(32);
                    if falsch {
                        t = t.text_color(RED);
                    }
                    let name = crate::sprache::t(name);
                    ui.add_enabled_ui(k != 1 || b.mobil.is_none(), |ui| {
                        ui.add_sized([w, ui.spacing().interact_size.y], t)
                    })
                    .inner
                    .on_hover_text(crate::sprache::satz!("{name} in Metern"));
                }
                if p.ziel.bearbeitbar(k) {
                    ui.checkbox(&mut b.setzen[k], "")
                        .on_hover_text(crate::sprache::t(
                            "Messung auch als Modellwert vorschlagen",
                        ));
                } else {
                    ui.label("–").on_hover_text(crate::sprache::t(
                        "Abgeleitetes Maß. Geometrie im Modell ändern.",
                    ));
                }
                if !kurz {
                    ui.label(txt(status.text()).color(farbe(status)))
                        .on_hover_text(crate::sprache::t(status.schritt()));
                }
                ui.end_row();
            }
        });
}
fn felder(ui: &mut Ui, b: &mut Eingabe, p: &Pruefung<'_>) {
    let breit = ui.available_width();
    let kurz = breit < 645.;
    let feld = ((breit - 36.) / 3.).clamp(128., 286.);
    belegeingabe(ui, &mut b.standard, feld, true);
    ui.add_space(5.);
    ScrollArea::horizontal()
        .id_salt("messzeilen")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_max_width(breit);
            tabelle(ui, b, p, kurz);
        });
    ui.label(txt(
        "„Setzen“ ändert den Modellwert nach der Vorschau. Leere Felder bleiben offen.",
    ));
    ui.add_space(3.);
    belegeingabe(ui, &mut b.standard, feld, false);
    if b.werte.len() > 1 {
        let anzahl = b.einzel.iter().flatten().count();
        let titel = if anzahl > 0 {
            if anzahl == 1 {
                crate::sprache::t("1 eigener Maßbeleg").to_owned()
            } else {
                crate::sprache::satz!("{anzahl} eigene Maßbelege")
            }
        } else {
            crate::sprache::t("Einzelne Maße separat belegen").to_owned()
        };
        CollapsingHeader::new(titel).id_salt("einzelbeleg").show(ui,|ui|{
            ui.label(txt("Ohne eigene Angabe gilt der Beleg der Gruppe. Abweichende Belege bleiben auch bei Änderungen der Gruppe erhalten."));
            for(k,name)in p.ziel.namen().iter().enumerate(){
                if k==1 && b.mobil.is_some(){ui.label(crate::sprache::t("Brüstung · beide Mobilbelege gebunden"));continue;}
                ui.push_id(k,|ui|{
                    let mut aktiv=b.einzel.get(k).is_some_and(|b|b.is_some());
                    if ui.checkbox(&mut aktiv,crate::sprache::t(name)).changed(){
                        b.einzel.resize_with(b.werte.len(),||None);
                        b.einzel[k]=aktiv.then(||b.standard.clone());
                    }
                    if let Some(Some(e))=b.einzel.get_mut(k){
                        let feld=((ui.available_width()-36.)/3.).clamp(124.,284.);
                        belegeingabe(ui,e,feld,true);belegeingabe(ui,e,feld,false);
                    }
                });
            }
        });
    }
}
fn belegeingabe(ui: &mut Ui, b: &mut Belegform, feld: f32, kopf: bool) {
    if kopf {
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.label(txt("Herkunft"));
                ComboBox::from_id_salt("methode")
                    .width(feld)
                    .selected_text(crate::sprache::t(b.methode.text()))
                    .show_ui(ui, |ui| {
                        for x in Methode::ALLE {
                            ui.selectable_value(&mut b.methode, x, crate::sprache::t(x.text()));
                        }
                    });
            });
            eintrag(ui, "Messbeleg", &mut b.quelle, feld, "Kennung und Punkt");
            eintrag(
                ui,
                "Kontrollbeleg",
                &mut b.kontrolle,
                feld,
                "Unabhängige Messung",
            );
        });
    } else {
        ui.horizontal_wrapped(|ui| {
            for (k, label) in ["± Messung in mm", "± Kontrolle in mm", "Grenze in mm"]
                .iter()
                .enumerate()
            {
                eintrag(ui, label, &mut b.mm[k], feld, "offen");
            }
        });
        ui.add(
            TextEdit::multiline(&mut b.notiz)
                .desired_width(f32::INFINITY)
                .desired_rows(1)
                .hint_text(crate::sprache::t(
                    "Notiz zu Messpunkt, Stand und Sichtbarkeit",
                ))
                .char_limit(4000),
        );
    }
}

fn differenz(a: Option<f64>, b: Option<f64>) -> String {
    a.zip(b)
        .map(|(x, y)| format!("{:+.2}", (x - y) * 1000.).replace('.', crate::sprache::dezimal()))
        .unwrap_or_else(|| "–".into())
}
fn vergleich(ui: &mut Ui, jetzt: &Pruefung<'_>, alt: &[Option<f64>], reihe: &Reihe) {
    ScrollArea::horizontal()
        .id_salt("messvergleich")
        .show(ui, |ui| {
            Grid::new("ergebnis")
                .striped(true)
                .min_col_width(10.)
                .spacing(vec2(12., 6.))
                .show(ui, |ui| {
                    for k in [
                        "Maß", "Bisher m", "Neu m", "Δ M", "Δ K", "M − K", "Ergebnis",
                    ] {
                        ui.label(txt(k));
                    }
                    ui.end_row();
                    for (k, (&v, d)) in jetzt.werte.iter().zip(&reihe.werte).enumerate() {
                        ui.label(crate::sprache::t(jetzt.ziel.namen()[k]));
                        ui.label(mass(alt[k]));
                        ui.label(RichText::new(mass(v)).color(if v != alt[k] {
                            TEAL
                        } else {
                            INK
                        }));
                        ui.label(differenz(v, d.messung));
                        ui.label(differenz(v, d.kontrolle));
                        ui.label(differenz(d.messung, d.kontrolle));
                        let s = jetzt.status[k];
                        ui.label(txt(s.text()).color(farbe(s)))
                            .on_hover_text(s.schritt());
                        ui.end_row();
                    }
                });
        });
    ui.label(txt("Differenzen in mm. Δ M und Δ K vergleichen das Modell mit Messung und Kontrolle. M − K vergleicht beide Belege."));
    ui.label(txt(jetzt.stand().schritt()).color(farbe(jetzt.stand())));
}

// Den übrigen Messblock unverändert lassen. Eine andere Beobachtung braucht
// einen neuen Eintrag, kein Überschreiben des Quellwerts in der Tabelle.
impl Eingabe {
    fn bruestung(&mut self, b: &Beleg, w: &Werte, spur: messbuch::Mobilbezug) {
        let n = self.werte.len();
        self.einzel.resize_with(n, || None);
        let mut neu = Belegform::aus(b);
        neu.mm[2] = self.einzel[1].as_ref().unwrap_or(&self.standard).mm[2].clone();
        self.einzel[1] = Some(neu);
        self.werte[1] = [dez(w.messung), dez(w.kontrolle)];
        self.setzen.fill(false);
        self.setzen[1] = true;
        self.mobil = Some(spur);
    }
    fn ohne_mobilwert(&mut self) {
        self.werte[1] = Default::default();
        self.einzel[1] = None;
        self.setzen[1] = false;
        self.mobil = None;
    }
}
fn mobilmessung(ui: &mut Ui, m: &Modell, f: &mut Formular, survey: &crate::spatial::Survey) {
    let Ziel::Oeffnung(wid, id) = &f.ziel else {
        return;
    };
    if !m.waende.iter().any(|w| {
        w.id == *wid
            && w.oeffnungen
                .iter()
                .any(|o| o.id == *id && o.art == "Fenster")
    }) {
        return;
    }
    let ort = survey.mobilort();
    if ort.is_empty() && f.text.mobil.is_none() {
        if f.text.werte[1][0].is_empty() {
            ui.label(txt("Brüstung verdeckt? Unter Aufnahmen ein mobiles Projekt und den Ort wählen. Hier lässt sich anschließend der Nachmessauftrag speichern."));
        }
        return;
    }
    if !ort.is_empty() {
        ui.collapsing(crate::sprache::t("Brüstung vor Ort nachmessen"),|ui|{
            ui.label(&ort);
            match survey.auftrag_zeichnung(m,&f.ziel){
                Err(e)=>{ui.colored_label(WARNUNG,crate::sprache::meldung(e));}
                Ok(job)=>{
                    job.save(ui,survey);
                    match survey.mobilwerte(&job){
                        Ok(Some((b,w,spur)))=>{
                            ui.label(format!("{} m · {}   /   {} m · {}", dez(w.messung),b.quelle,dez(w.kontrolle),b.kontrolle));
                            if f.text.mobil.as_ref()!=Some(&spur) && ui.add_enabled(!f.offen(),Button::new(crate::sprache::t("Nur Brüstung mit beiden Belegen vorschlagen"))).clicked(){
                                f.text.bruestung(&b,&w,spur);
                                f.fehler.clear();
                                f.bezug_geprueft=false;
                            }
                        }
                        Ok(None)=>{ui.label(crate::sprache::t("Neue .kaufnahme mit Messung und Kontrolle im selben Projekt einlesen."));}
                        Err(e)=>{ui.colored_label(WARNUNG,crate::sprache::meldung(e));}
                    }
                }
            }
        });
    }
    if let Some(spur) = &f.text.mobil {
        if spur.veraltet {
            ui.colored_label(
                WARNUNG,
                crate::sprache::t(
                    "Mobiles Messpaar geändert oder entfernt. Den aktuellen Stand neu laden.",
                ),
            );
        }
        if let Some(Some(b)) = f.text.einzel.get_mut(1) {
            ui.label(crate::sprache::satz!(
                "Brüstung · {} ± {} mm · {} ± {} mm",
                b.quelle,
                b.mm[0],
                b.kontrolle,
                b.mm[1]
            ));
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::sprache::t("Prüfgrenze in mm"));
                ui.add(
                    TextEdit::singleline(&mut b.mm[2])
                        .desired_width(80.)
                        .hint_text(crate::sprache::t("offen")),
                );
            });
        }
        if ui.small_button(crate::sprache::t("Brüstung neu von Hand erfassen")).on_hover_text(crate::sprache::t("In der Eingabe beide Mobilwerte entfernen. Die frühere Messreihe bleibt im Verlauf.")).clicked(){f.text.ohne_mobilwert();}
    }
}
fn messreihe(
    survey: &crate::spatial::Survey,
    ui: &mut Ui,
    p: &Pruefung<'_>,
    m: &Modell,
    form: &mut Formular,
) -> (AktionMessung, bool) {
    let mut aktion = AktionMessung::Nichts;
    let mut reset = false;
    if let Some(v) = &form.vorschau {
        let index = Index::neu(&v.modell);
        let neu = index.ergebnis(&p.ziel).expect("geprüfter Messentwurf");
        ui.label(title("Vorschau", 18.));
        let r = neu.reihe.expect("Messung");
        ui.label(crate::sprache::satz!(
            "{} · {} geprüft von {}",
            if r.einzel.is_empty() {
                r.beleg.methode.text()
            } else {
                "Einzeln belegt"
            },
            neu.erledigt(),
            neu.werte.len()
        ));
        if matches!(p.ziel, Ziel::Versatz(_)) && p.werte != neu.werte {
            ui.label(txt("Der direkte Messwert ersetzt den bisherigen Geschossanteil und verschiebt alle zugeordneten Bauteile.").color(WARNUNG));
        }
        vergleich(ui, &neu, &p.werte, r);
        let b = messbuch::zahlen(m);
        let n = messbuch::zahlen(&v.modell);
        if n.veraendert > b.veraendert {
            ui.label(txt(crate::sprache::satz!("{} weitere Maße haben einen geänderten Bezug. Nach der Übernahme erneut prüfen.",n.veraendert-b.veraendert)).color(WARNUNG));
        }
        let geaendert = p.werte != neu.werte;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(aktionstaste(if geaendert {
                    crate::sprache::t("Messung und Modell übernehmen")
                } else {
                    crate::sprache::t("Messung eintragen")
                }))
                .clicked()
            {
                match form
                    .bestaetigen(m)
                    .and_then(|neu| survey.mobilvorschau(&neu).map(|_| neu))
                {
                    Ok(neu) => aktion = AktionMessung::Speichern(neu, p.ziel.clone()),
                    Err(e) => form.fehler = e,
                }
            }
            if ui.button(crate::sprache::t("Korrigieren")).clicked() {
                form.vorschau = None;
            }
        });
    } else {
        if p.ziel.wand().is_some_and(|id| {
            m.messimporte
                .iter()
                .any(|e| !e.zurueckgenommen && !e.platte && e.wand == id)
        }) {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !form.offen(),
                        Button::new(crate::sprache::t("Werte aus dem Messlauf laden")),
                    )
                    .on_hover_text(crate::sprache::t(
                        "In die Eingabefelder laden. Frühere Messreihen bleiben erhalten.",
                    ))
                    .clicked()
                {
                    aktion = AktionMessung::Laden(p.ziel.clone());
                }
                ui.label(txt("Herkunft und Unsicherheiten prüfen."));
            });
        }
        mobilmessung(ui, m, form, survey);
        felder(ui, &mut form.text, p);
        if form.bezug_offen {
            ui.label(txt("Die bisherigen Messwerte stammen aus einem anderen Bearbeitungsstand. Bei veränderter Achse, Bezugshöhe oder Zuordnung neu messen.").color(WARNUNG));
            ui.checkbox(
                &mut form.bezug_geprueft,
                crate::sprache::t("Lage und Bezug der Messwerte am aktuellen Bauteil geprüft"),
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(aktionstaste(crate::sprache::t("Vorschau prüfen")))
                .clicked()
            {
                let result = form.pruefen(m).and_then(|_| {
                    survey.mobilvorschau(&form.vorschau.as_ref().ok_or("Vorschau fehlt.")?.modell)
                });
                if result.is_err() {
                    form.vorschau = None;
                }
                form.fehler = result.err().unwrap_or_default();
            }
            if form.offen() && ui.button(crate::sprache::t("Eingabe verwerfen")).clicked() {
                reset = true;
            }
            if p.reihe.is_some()
                && !form.offen()
                && ui
                    .button(crate::sprache::t("Neue Messreihe"))
                    .on_hover_text(crate::sprache::t(
                        "Mit leeren Feldern beginnen. Bisherige Messungen bleiben im Verlauf.",
                    ))
                    .clicked()
            {
                form.text = Eingabe {
                    werte: vec![Default::default(); p.werte.len()],
                    setzen: vec![false; p.werte.len()],
                    ..Default::default()
                };
                form.bezug_offen = false;
                form.bezug_geprueft = false;
                form.fehler.clear();
            }
        });
        if !form.fehler.is_empty() {
            ui.label(txt(&form.fehler).color(RED));
            if form.basis != messbuch::digest(m)
                && ui
                    .button(crate::sprache::t(
                        "Eingabe mit dem aktuellen Modell vergleichen",
                    ))
                    .clicked()
            {
                form.original = Eingabe::neu(p);
                form.basis = messbuch::digest(m);
                form.bezug_offen = true;
                form.bezug_geprueft = false;
                form.text.setzen.fill(false);
                form.fehler.clear();
            }
        }
    }
    if let Some(r) = p.reihe {
        ui.collapsing(
            crate::sprache::t("Prüfergebnis und frühere Messungen"),
            |ui| {
                vergleich(ui, p, &r.zeichnung, r);
                for (j, h) in m
                    .messbuch
                    .reihen
                    .iter()
                    .enumerate()
                    .rev()
                    .filter(|(_, r)| r.ziel == p.ziel)
                {
                    let b = &h.beleg;
                    ui.separator();
                    ui.label(crate::sprache::satz!(
                        "#{} · {} · {} · Kontrolle {}",
                        j + 1,
                        if h.einzel.is_empty() {
                            b.methode.text()
                        } else {
                            "Einzelbelege"
                        },
                        h.kennung(false),
                        if h.kennung(true).is_empty() {
                            "offen".into()
                        } else {
                            h.kennung(true)
                        }
                    ));
                    if let Some(punkte) = &h.punkte {
                        for (n, (titel, punkt, _)) in punkte.iter().enumerate() {
                            ui.label(txt(format!(
                                "{} · {titel} · {} · {}",
                                if n == 0 { "A" } else { "B" },
                                punkt.name,
                                punkt.text()
                            )));
                        }
                    }
                    if h != r
                        && !form.offen()
                        && ui
                            .small_button(crate::sprache::t("Frühere Werte in die Eingabe laden"))
                            .clicked()
                    {
                        form.bezug_offen = true;
                        form.bezug_geprueft = false;
                        form.text = Eingabe {
                            mobil: h.mobil.clone(),
                            standard: Belegform::aus(b),
                            einzel: h
                                .einzel
                                .iter()
                                .map(|b| b.as_ref().map(Belegform::aus))
                                .collect(),
                            werte: h
                                .werte
                                .iter()
                                .map(|v| [dez(v.messung), dez(v.kontrolle)])
                                .collect(),
                            setzen: vec![false; h.werte.len()],
                        };
                    }
                    ui.label(txt(crate::sprache::satz!(
                        "Unsicherheiten {} / {} mm · Grenze {} mm",
                        mass(b.genauigkeit_mm),
                        mass(b.kontrollgenauigkeit_mm),
                        mass(b.grenze_mm)
                    )));
                    for (n, (name, w)) in h.ziel.namen().iter().zip(&h.werte).enumerate() {
                        let b = h.fuer(n);
                        ui.label(txt(format!(
                            "{name}    {} / {} m · {} · {} / {}",
                            mass(w.messung),
                            mass(w.kontrolle),
                            b.methode.text(),
                            b.quelle,
                            b.kontrolle
                        )));
                    }
                    if !b.notiz.is_empty() {
                        ui.label(&b.notiz);
                    }
                }
            },
        );
    }
    ui.collapsing(crate::sprache::t("Wie wird geprüft?"),|ui|{
        ui.label(crate::sprache::t("Ein Maß ist geprüft, wenn die Zeichnung und beide Messungen auch mit den eingetragenen Unsicherheiten innerhalb der Grenze liegen. Die Unsicherheiten werden beim Vergleich beider Messungen addiert."));
        ui.label(crate::sprache::t("Bitte zwei tatsächlich unabhängige Messungen zuordnen. Eine weitere Kennung allein belegt keine Unabhängigkeit. Planmaße und Bildannahmen bleiben als solche ausgewiesen."));
        ui.label(crate::sprache::t("Die Vorderkante liegt rechts der Achse in Richtung A nach B. Ihre Koordinaten beziehen sich auf die Unterkante der Wand. Die Station einer Öffnung beginnt an A."));
    });
    (aktion, reset)
}

impl Platz {
    fn bauteile(&mut self, ui: &mut Ui, idx: &Index<'_>, auswahl: &mut Option<Ziel>, hoehe: f32) {
        ui.label(title("Bauteile", 16.));
        ui.add(
            TextEdit::singleline(&mut self.suche)
                .desired_width(f32::INFINITY)
                .hint_text(crate::sprache::t("Name, Kennung, Beleg …")),
        );
        ComboBox::from_id_salt("messfilter")
            .width(ui.available_width())
            .selected_text(crate::sprache::t(self.filter.text()))
            .show_ui(ui, |ui| {
                use Filter::*;
                for f in [
                    Alle, Offen, Abweichung, Geprueft, Fenster, Dicke, Lage, Strecken,
                ] {
                    ui.selectable_value(&mut self.filter, f, crate::sprache::t(f.text()));
                }
            });
        let q = self.suche.trim().to_lowercase();
        let liste = idx
            .ziele()
            .into_iter()
            .filter_map(|z| {
                let p = idx.ergebnis(&z)?;
                let passt = q.is_empty()
                    || z.anzeige().to_lowercase().contains(&q)
                    || z.titel().to_lowercase().contains(&q)
                    || p.quelle.to_lowercase().contains(&q)
                    || p.reihe.is_some_and(|r| {
                        format!("{} {}", r.kennung(false), r.kennung(true))
                            .to_lowercase()
                            .contains(&q)
                    });
                (passt && self.filter.passt(&p)).then_some((z, p.stand()))
            })
            .collect::<Vec<_>>();
        let aktuell = liste
            .iter()
            .position(|(z, _)| Some(z) == self.ziel.as_ref());
        let eingeschraenkt = !q.is_empty() || self.filter != Filter::Alle;
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(crate::sprache::satz!("{} Treffer", liste.len())));
            if eingeschraenkt && ui.small_button(crate::sprache::t("Alle zeigen")).clicked() {
                self.suche.clear();
                self.filter = Filter::Alle;
                self.positionieren = true;
            }
        });
        if aktuell.is_none() && eingeschraenkt && !liste.is_empty() {
            ui.label(txt("Die Auswahl ist ausgeblendet.").color(WARNUNG));
        }
        ui.separator();
        if liste.is_empty() {
            ui.label(txt("Suche oder Filter ändern."));
            return;
        }
        const ZEILENHOEHE: f32 = 45.;
        let mut zeige = ScrollArea::vertical()
            .id_salt(("messliste", &q, self.filter as u8))
            .max_height(hoehe)
            .auto_shrink([false, true]);
        if let Some(k) = aktuell.filter(|_| self.positionieren) {
            self.positionieren = false;
            let mitte = (k as f32 + 0.5) * (ZEILENHOEHE + ui.spacing().item_spacing.y);
            zeige = zeige.vertical_scroll_offset((mitte - hoehe / 2.).max(0.));
        }
        zeige.show_rows(ui, ZEILENHOEHE, liste.len(), |ui, range| {
            for k in range {
                let (z, s) = &liste[k];
                let (r, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), ZEILENHOEHE), Sense::click());
                let aktiv = Some(z) == self.ziel.as_ref();
                if aktiv || resp.hovered() {
                    ui.painter()
                        .rect_filled(r, 5., if aktiv { SOFT } else { PAPER });
                }
                let name = z.anzeige();
                let mut titel = name.chars().take(27).collect::<String>();
                if titel.len() < name.len() {
                    titel.push('…');
                }
                let stift = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                stift.text(
                    r.left_top() + vec2(8., 4.),
                    Align2::LEFT_TOP,
                    titel,
                    sem(13.),
                    INK,
                );
                stift.text(
                    r.left_top() + vec2(8., 24.),
                    Align2::LEFT_TOP,
                    crate::sprache::t(s.text()),
                    FontId::proportional(12.),
                    farbe(*s),
                );
                if resp.on_hover_text(name).clicked() {
                    *auswahl = Some(z.clone());
                }
            }
        });
    }
    fn detail(
        &mut self,
        survey: &crate::spatial::Survey,
        ui: &mut Ui,
        m: &Modell,
        p: &Pruefung<'_>,
        auswahl: &mut Option<Ziel>,
    ) -> AktionMessung {
        let mut aktion = AktionMessung::Nichts;
        ui.horizontal_wrapped(|ui| {
            ui.label(title(&p.ziel.anzeige(), 18.));
            ui.label(txt(p.stand().text()).color(farbe(p.stand())));
            if !matches!(p.ziel, Ziel::Strecke(_))
                && ui.small_button(crate::sprache::t("Im Modell")).clicked()
            {
                aktion = AktionMessung::Ansehen(p.ziel.clone(), Sicht::Grundriss);
            }
            if p.ziel.wand().is_some()
                && ui.small_button(crate::sprache::t("Wandansicht")).clicked()
            {
                aktion = AktionMessung::Ansehen(p.ziel.clone(), Sicht::Schnitt);
            }
        });
        if let Ziel::Strecke(s) = &p.ziel {
            strecke::anzeigen(ui, m, s);
            if s.art.vorzeichen() {
                ui.label(txt("Vorzeichen beachten · B minus A."));
            }
        }
        if matches!(p.ziel, Ziel::Dachfenster(..)) {
            ui.label(txt("Maße im Grundriss entlang X und Y ab der ersten Dachecke. Die Breite in der Schräge lässt sich über eine räumliche Prüfstrecke kontrollieren."));
        }
        if let Some(w) = p.ziel.wand() {
            ui.horizontal_wrapped(|ui| {
                for (s, z) in [
                    ("Wand", Ziel::Wand(w.into())),
                    ("Dicke", Ziel::Dicke(w.into())),
                    ("Vorderkante", Ziel::Lage(w.into())),
                ] {
                    if ui.selectable_label(p.ziel == z, crate::sprache::t(s)).clicked() {
                        *auswahl = Some(z);
                    }
                }
                if let Some(wand) = m.waende.iter().find(|x| x.id == w) {
                    if m.dachbindung(wand){
                        ui.label(txt("Die Eingabehöhe ersetzt kein Dachprofil. Den lokalen Wandkopf über eine Prüfstrecke zur Dachunterkante prüfen.").color(WARNUNG));
                    }
                    if !wand.oeffnungen.is_empty() {
                        ui.menu_button(crate::sprache::t("Öffnungen"), |ui| {
                            for o in &wand.oeffnungen {
                                if ui.button(format!("{} · {}", o.id, o.art)).clicked() {
                                    *auswahl = Some(Ziel::Oeffnung(w.into(), o.id.clone()));
                                    ui.close_menu();
                                }
                            }
                        });
                    }
                    ui.label(RichText::new(&m.ebenen[wand.ebene].name).size(12.).color(SUB));
                }
            });
        }
        if !p.quelle.trim().is_empty() {
            ui.add(
                Label::new(txt(crate::sprache::satz!(
                    "Quelle der Zeichnung · {}",
                    p.quelle
                )))
                .truncate(),
            )
            .on_hover_text(p.quelle);
        }
        ui.label(txt(p.stand().schritt()).color(farbe(p.stand())));
        ui.separator();
        let f = self.formular.get_or_insert_with(|| Formular::neu(m, p));
        let bildaktion = bildmass::anzeige(ui, m, p, f);
        if !matches!(bildaktion, AktionMessung::Nichts) {
            aktion = bildaktion;
        }
        let (a, reset) = ui
            .push_id(("messen", p.ziel.titel()), |ui| {
                messreihe(survey, ui, p, m, f)
            })
            .inner;
        if !matches!(a, AktionMessung::Nichts) {
            aktion = a;
        }
        if reset {
            self.formular = None;
            self.wunsch = None;
        }
        aktion
    }

    fn zeigen(
        &mut self,
        ui: &mut Ui,
        m: &Modell,
        survey: &crate::spatial::Survey,
    ) -> AktionMessung {
        if let Some(s) = &mut self.strecke {
            let (fertig, wahl) = s.zeigen(ui, m);
            if fertig {
                self.strecke = None;
            }
            if let Some(z) = wahl {
                self.waehlen(z);
            }
            return AktionMessung::Nichts;
        }
        let schmal = ui.available_width() < 906.;
        let mut aktion = AktionMessung::Nichts;
        let index = Index::neu(m);
        let ziele = index.ziele();
        let mut auswahl = None;
        let mut p = self.ziel.as_ref().and_then(|z| index.ergebnis(z));
        if p.is_none() && !self.offen() {
            self.formular = None;
            self.ziel = ziele.first().cloned();
            p = self.ziel.as_ref().and_then(|z| index.ergebnis(z));
        }
        let b = messbuch::zahlen(m);
        ui.horizontal_wrapped(|ui| {
            ui.label(bold("Maßkontrolle",15.));
            if schmal && ui.selectable_label(self.liste, crate::sprache::t("Bauteile")).clicked() {
                self.liste = !self.liste;
                self.positionieren = self.liste;
            }
            if ui.add_enabled(b.geprueft<b.masse,Button::new(crate::sprache::t("Nächste offene Stelle"))).clicked() {
                let k = ziele
                    .iter()
                    .position(|z| Some(z) == self.ziel.as_ref())
                    .map(|i| i + 1)
                    .unwrap_or_default();
                if let Some(z) = ziele.iter().cycle().skip(k).take(ziele.len()).find(|z| {
                    index
                        .ergebnis(z)
                        .is_some_and(|p| p.stand() != Status::Geprueft)
                }) {
                    auswahl = Some(z.clone());
                }
            }
            if ui
                .add_enabled(
                    !self.offen() && m.einheit == "m",
                    Button::new(crate::sprache::t("Prüfstrecke …")),
                )
                .on_hover_text(crate::sprache::t("Abstand oder Höhenunterschied zwischen zwei Modellpunkten prüfen"))
                .clicked()
            {
                self.strecke = Some(strecke::Auswahl::neu(m, self.ziel.as_ref()));
            }
            if ui.button(crate::sprache::t("Prüfbericht …")).clicked(){aktion=AktionMessung::Bericht;}
            ui.separator();
            if let Some(e)=&p{
                ui.label(txt(crate::sprache::satz!("Auswahl · {} von {} Maßen geprüft",e.erledigt(),e.werte.len())));
            }
            let t=if b.konflikt+b.veraendert>0 {format!("Projekt · {} abweichend · {} geändert",b.konflikt,b.veraendert)}else{"Projektstand".into()};
            ui.menu_button(txt(t).color(if b.konflikt+b.veraendert>0{RED}else{INK}),|ui|{
                ui.set_max_width(348.);
                ui.label(bold("Maße im Aufmaß",15.));
                ui.label(crate::sprache::satz!("{} von {} Maßen geprüft",b.geprueft,b.masse));
                ui.label(crate::sprache::satz!("{} fehlend · {} ohne abgeschlossene Kontrolle",b.fehlt,b.ohne_kontrolle));
                ui.label(crate::sprache::satz!("{} abweichend · {} geändert",b.konflikt,b.veraendert));
                ui.label(txt("Ein Wandfuß hat zwei Endpunkte mit jeweils drei Koordinaten. Jede Koordinate zählt als eigenes Maß."));
                if ui.button(crate::sprache::t("Abschlussplatte prüfen")).clicked(){auswahl=Some(Ziel::Abschluss);ui.close_menu();}
            });
        });
        ui.add_space(6.);
        if let Some(w) = &self.wunsch.clone() {
            let w = w.clone();
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    txt(crate::sprache::satz!(
                        "Vor dem Wechsel zu „{}“ die Eingabe abschließen.",
                        w.titel()
                    ))
                    .color(WARNUNG),
                );
                if ui.button(crate::sprache::t("Hier bleiben")).clicked() {
                    self.wunsch = None;
                }
                if ui
                    .button(crate::sprache::t("Eingabe verwerfen und wechseln"))
                    .clicked()
                {
                    self.formular = None;
                    self.waehlen(w);
                }
            });
            if self.formular.is_none() {
                return AktionMessung::Nichts;
            }
        }
        let Some(p) = p else {
            if self.offen() {
                ui.label(crate::sprache::t("Die Zuordnung hat sich geändert. Das ursprüngliche Bauteil ist nicht mehr verfügbar."));
                if ui.button(crate::sprache::t("Eingabe verwerfen")).clicked() {
                    *self = Default::default();
                }
            } else {
                ui.label(crate::sprache::t(
                    "Im Modell zuerst ein Bauteil anlegen oder aus einer Aufnahme übernehmen.",
                ));
            }
            return aktion;
        };
        if m.einheit != "m" {
            ui.label(txt("Das Modell ist relativ. Im Grundriss über eine bekannte Messstrecke kalibrieren.").color(WARNUNG));
            return aktion;
        }
        let hoehe = (ui.ctx().screen_rect().height() - 340.).clamp(222., 870.);
        let mut detail = |s: &mut Platz, ui: &mut Ui, wahl: &mut Option<Ziel>| {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                let a = s.detail(survey, ui, m, &p, wahl);
                if !matches!(a, AktionMessung::Nichts) {
                    aktion = a;
                }
            });
        };
        if schmal {
            if self.liste {
                card().show(ui, |ui| self.bauteile(ui, &index, &mut auswahl, 200.));
            }
            detail(self, ui, &mut auswahl);
        } else {
            ui.horizontal_top(|ui| {
                // Ein Rahmen erbt sonst die horizontale Anordnung der beiden
                // Spalten. Suche und Filter verdrängen dann die Trefferliste.
                ui.vertical(|ui| {
                    card().show(ui, |ui| {
                        ui.set_width(224.);
                        self.bauteile(ui, &index, &mut auswahl, hoehe);
                    });
                });
                ui.add_space(4.);
                ui.vertical(|ui| detail(self, ui, &mut auswahl));
            });
        }
        if let Some(z) = auswahl {
            self.waehlen(z);
        }
        aktion
    }
}
impl App {
    pub(super) fn messauswahl(&mut self) {
        if self.messplatz.offen() {
            return;
        }
        self.messplatz.aktualisieren();
        let Some(m) = self.stand.modell.as_ref() else {
            return;
        };
        let b = &self.platz.blatt;
        // Die Position eines Bauteils in einer Vorschau ist kein Bezug
        // auf die unveränderte Zeichnung.
        if self.platz.agent.vorschau(m).is_some() {
            return;
        }
        if let Some(z) = b.bestandsteil().and_then(|t| t.messziel()) {
            self.messplatz.waehlen(z);
        } else if let Some(w) = b.objekt(m) {
            if let Some(o) = b.loch.and_then(|k| w.oeffnungen.get(k)) {
                self.messplatz
                    .waehlen(Ziel::Oeffnung(w.id.clone(), o.id.clone()));
            } else if let Some(p) = Index::neu(m).wandpruefung(&w.id) {
                self.messplatz.waehlen(p.ziel);
            }
        }
    }
    pub(super) fn agent_messbuch(&mut self, z: Ziel, laden: bool) -> R<()> {
        if self.messplatz.offen() {
            return Err("Zuerst die offene Messung eintragen oder verwerfen.".into());
        }
        let m = self.stand.modell.as_ref().ok_or("Das Aufmaß fehlt.")?;
        if self.platz.agent.vorschau(m).is_some() {
            return Err("Bitte zuerst den Modellvorschlag abschließen.".into());
        }
        let mut f = Formular::neu(m, &Index::neu(m).ergebnis(&z).ok_or("Fenster fehlt.")?);
        if laden {
            let s = &self.stand.fach.survey;
            let job = s.auftrag_zeichnung(m, &z)?;
            let (b, w, spur) = s
                .mobilwerte(&job)?
                .ok_or("Das mobile Messpaar ist nicht mehr verfügbar.")?;
            f.text.bruestung(&b, &w, spur);
        }
        self.messen(z);
        self.messplatz.formular = Some(f);
        Ok(())
    }
    pub(super) fn messen(&mut self, z: Ziel) {
        self.weg(Seite::Pruefung);
        self.messplatz.waehlen(z);
        if let Some(m) = &self.stand.modell {
            Self::messziel_ins_blatt(&self.messplatz, &mut self.platz.blatt, m);
        }
    }
    fn messziel_ins_blatt(messplatz: &Platz, b: &mut crate::atelier::zeichnung::Blatt, m: &Modell) {
        if let Some(z) = messplatz.ziel.as_ref() {
            if let Some((i, w)) = z
                .wand()
                .and_then(|id| m.waende.iter().enumerate().find(|(_, w)| w.id == id))
            {
                let loch = if let Ziel::Oeffnung(_, id) = z {
                    w.oeffnungen.iter().position(|o| o.id == *id)
                } else {
                    None
                };
                if b.ebene != w.ebene {
                    b.ebene(w.ebene);
                }
                b.wahl(Some(i), loch);
            } else if let Some(t) = crate::atelier::zeichnung::Bestandsteil::aus_messziel(z) {
                b.bestand_waehlen(t, m);
            } else if let Ziel::Ebene(name) | Ziel::Aufbau(name) = z {
                if let Some(k) = m.ebenen.iter().position(|e| e.name == *name) {
                    b.ebene(k);
                }
            } else {
                b.wahl(None, None);
            }
        }
    }
    pub(super) fn messung_abschliessen(&mut self) {
        self.weg(Seite::Pruefung);
        self.melden(crate::sprache::t("Im Messbuch gibt es eine offene Eingabe. Über die Vorschau eintragen oder die Eingabe verwerfen."),true);
    }
    fn zeigen_im_modell(&mut self, z: &Ziel, s: Sicht) {
        let Some(m) = self.stand.modell.as_ref() else {
            return;
        };
        let w = z
            .wand()
            .and_then(|id| m.waende.iter().position(|w| w.id == id));
        let o = if let (Some(k), Ziel::Oeffnung(_, id)) = (w, z) {
            m.waende[k].oeffnungen.iter().position(|o| o.id == *id)
        } else {
            None
        };
        let ebene = match z {
            Ziel::Ebene(name) | Ziel::Aufbau(name) => m.ebenen.iter().position(|e| e.name == *name),
            Ziel::Teilgeschoss(k) => m.teilgeschosse.get(*k).map(|p| p.ebene),
            Ziel::Treppe(k) => m.treppen.get(*k).map(|p| p.ebene),
            Ziel::Platte(k) => m.flaechen.get(*k).map(|p| p.ebene),
            _ => w.map(|k| m.waende[k].ebene),
        };
        let t = crate::atelier::zeichnung::Bestandsteil::aus_messziel(z);
        self.ansicht.liste = false;
        self.fensterpruefung(false);
        let b = &mut self.platz.blatt;
        b.teil = None;
        if let Some(k) = ebene {
            b.ebene(k);
        }
        b.ansicht(
            if matches!(
                z,
                Ziel::Dach(_) | Ziel::Dachfenster(..) | Ziel::Platte(_) | Ziel::Versatz(_)
            ) {
                Sicht::Raum
            } else {
                s
            },
        );
        b.wahl(w, o);
        if let Some((t, m)) = t.zip(self.stand.modell.as_ref()) {
            b.bestand_waehlen(t, m);
        }
        b.fit();
        self.platz.panel = Panel::Eigenschaften;
        self.weg(Seite::Modell);
    }
    pub(super) fn messbuch(&mut self, ui: &mut Ui) {
        let Some(m) = &self.stand.modell else {
            ui.label(title("Messungen am Bestand", 23.));
            ui.label(crate::sprache::t("Die PLAN-Quelle ist schreibgeschützt. Unabhängige Kontrollpunkte, Wandmaße und Öffnungen erfasst du im Messlauf unter Aufnahmen. Das Messbuch für die Zeichnung gehört zu einem eigenen Aufmaß."));
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(aktionstaste(crate::sprache::t("Zum Messlauf")))
                    .clicked()
                {
                    self.weg(Seite::Arbeit);
                }
                if ui.button(crate::sprache::t("Aufmaß öffnen …")).clicked() {
                    self.anfordern(Aktion::Oeffnen(Datei::Plan), ui.ctx());
                }
                if ui.button(crate::sprache::t("Neues Aufmaß")).clicked() {
                    self.anfordern(Aktion::Neu, ui.ctx());
                }
            });
            return;
        };
        if self.platz.agent.vorschau(m).is_some() {
            ui.label(crate::sprache::t(
                "Vor der Messung den Agentenvorschlag übernehmen oder verwerfen.",
            ));
            if ui
                .add(aktionstaste(crate::sprache::t("Vorschlag ansehen")))
                .clicked()
            {
                self.weg(Seite::Modell);
                self.platz.panel = Panel::Agent;
            }
            return;
        }
        let vorher = self.messplatz.ziel.clone();
        let aktion = self.messplatz.zeigen(ui, m, &self.stand.fach.survey);
        if vorher.is_some() && self.messplatz.ziel != vorher {
            Self::messziel_ins_blatt(&self.messplatz, &mut self.platz.blatt, m);
        }
        match aktion {
            AktionMessung::Nichts => (),
            AktionMessung::Laden(z) => {
                if let Some(f) = &mut self.messplatz.formular {
                    match self.stand.fach.survey.messwerte(m, &z) {
                        Ok((b, werte)) => {
                            f.bezug_geprueft = false;
                            f.text = Eingabe {
                                mobil: None,
                                standard: Belegform::aus(&b),
                                einzel: vec![],
                                setzen: vec![false; werte.len()],
                                werte: werte
                                    .iter()
                                    .map(|p| [dez(p.messung), dez(p.kontrolle)])
                                    .collect(),
                            };
                            f.fehler.clear();
                            self.melden(crate::sprache::t("Werte geladen. Abgeleitete Maße bleiben bis zur eigenen Messung Annahmen."),false);
                        }
                        Err(e) => f.fehler = e,
                    }
                }
            }
            AktionMessung::Bild(z, n, k, uv) => {
                self.zeigen_im_modell(&z, Sicht::Grundriss);
                self.platz.panel = Panel::Zu;
                self.platz.karte_schliessen();
                self.original(n, false);
                self.platz.belege.ablesen(z, k, uv);
            }
            AktionMessung::Bildstand(neu) => {
                let alt = self.stand.clone();
                self.stand.modell = Some(neu);
                self.stand.vorschlag = None;
                self.merke(alt, "Bildmaß im Vergleich ändern");
                self.messplatz.aktualisieren();
                self.transfer.aktualisieren();
                self.melden(
                    crate::sprache::t("Bildvergleich aktualisiert. Änderung mit Strg+S sichern."),
                    false,
                );
            }
            AktionMessung::Ansehen(z, s) => self.zeigen_im_modell(&z, s),

            AktionMessung::Speichern(neu, z) => {
                self.messung_uebernehmen(neu, &z);
            }
            AktionMessung::Bericht => {
                if self.messplatz.offen() {
                    self.messung_abschliessen();
                    return;
                }
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter(crate::sprache::t("Prüfbericht"), &["json"])
                    .set_file_name("Prüfbericht.json")
                    .save_file()
                {
                    match self.stand.fach.survey.bericht_schreiben(m, &p) {
                        Ok(()) => self.melden(
                            crate::sprache::t(
                                "Prüfbericht mit Messungen und Revisionen gesichert.",
                            ),
                            false,
                        ),
                        Err(e) => self.melden(e, true),
                    }
                }
            }
        }
    }
    fn messung_uebernehmen(&mut self, neu: Modell, z: &Ziel) {
        let vorher = self.stand.clone();
        self.stand.modell = Some(neu);
        self.stand.vorschlag = None;
        self.merke(vorher, &format!("Messung · {}", z.titel()));
        self.messplatz.formular = None;
        self.messplatz.wunsch = None;
        self.transfer.aktualisieren();
        self.melden(
            crate::sprache::t("Messung im Entwurf eingetragen. Mit Strg+S sichern."),
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bauteilliste_zeigt_die_auswahl_auch_weit_unten_und_nimmt_klicks_an() {
        let c = Context::default();
        let mut m = messbuch::tests::wand();
        let letzte = m.waende.pop().unwrap();
        for n in 1..=31 {
            let mut w = letzte.clone();
            w.id = format!("W-{n}");
            w.oeffnungen.clear();
            w.a[1] += n as f64;
            w.b[1] += n as f64;
            m.waende.push(w);
        }
        m.waende.push(letzte);
        let mut app = App::neu(&c, m.plan(), false, None);
        app.stand.modell = Some(m);
        app.messen(Ziel::Oeffnung("W".into(), "F".into()));
        let bild = |a: &mut App, events: Vec<Event>| {
            let ausgabe = c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
                    events,
                    ..Default::default()
                },
                |ctx| a.zeichnen(ctx),
            );
            let mut positionen = std::collections::BTreeMap::new();
            for element in ausgabe.shapes {
                if let epaint::Shape::Text(t) = element.shape {
                    let mitte = t.pos + t.galley.size() * 0.5;
                    if element.clip_rect.contains(mitte) {
                        positionen.insert(t.galley.text().to_owned(), mitte);
                    }
                }
            }
            positionen
        };
        for _ in 0..3 {
            bild(&mut app, vec![]);
        }
        let pos = bild(&mut app, vec![]);
        let filter = pos["Alle Bauteile"];
        let ziel = pos["W · Dicke"];
        assert!(filter.y > pos["Bauteile"].y && ziel.y > filter.y);
        assert!(ziel.x < pos["Wandansicht"].x && ziel.y < 720.);
        bild(&mut app, vec![Event::PointerMoved(ziel)]);
        for pressed in [true, false] {
            bild(
                &mut app,
                vec![Event::PointerButton {
                    pos: ziel,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        assert_eq!(app.messplatz.ziel, Some(Ziel::Dicke("W".into())));
        assert!(!app.messplatz.offen());
    }
    #[test]
    fn bruestung_vom_formular_bis_zum_wiederoeffnen() {
        let c = Context::default();
        let m = messbuch::tests::wand();
        let z = Ziel::Oeffnung("W".into(), "F".into());
        let mut a = App::neu(&c, m.plan(), false, None);
        a.stand.modell = Some(m.clone());
        a.messen(z.clone());
        let zeigen = |app: &mut App, w: f32, h: f32| {
            let _ = c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                    ..Default::default()
                },
                |ctx| {
                    app.zeichnen(ctx);
                    assert!(
                        ctx.used_rect().right() <= w + 2.,
                        "Messbuch bei {w} zu breit"
                    );
                },
            );
        };
        a.messplatz.strecke = Some(strecke::Auswahl::neu(&m, Some(&z)));
        zeigen(&mut a, 720., 620.);
        zeigen(&mut a, 1440., 900.);
        a.messplatz.strecke = None;
        zeigen(&mut a, 720., 620.);
        let f = a.messplatz.formular.as_mut().unwrap();
        f.text.standard = Belegform {
            methode: Methode::Feld,
            quelle: "Messung 1".into(),
            kontrolle: "Kontrolle 2".into(),
            mm: ["2".into(), "3".into(), "10".into()],
            ..Default::default()
        };
        f.text.werte[1] = ["0,92".into(), "0,923".into()];
        f.text.setzen[1] = true;
        f.pruefen(&m).unwrap();
        a.messplatz.waehlen(Ziel::Dicke("W".into()));
        assert_eq!(a.messplatz.ziel.as_ref(), Some(&z));
        zeigen(&mut a, 1280., 720.);
        assert_eq!(a.stand.modell.as_ref(), Some(&m));
        let v = a
            .messplatz
            .formular
            .as_mut()
            .unwrap()
            .bestaetigen(&m)
            .unwrap();
        a.messung_uebernehmen(v, &z);
        a.rueck(false);
        assert_eq!(a.stand.modell.as_ref(), Some(&m));
        a.rueck(true);
        let datei = std::env::temp_dir().join(format!("{}-messbuch.survey.json", m.id));
        entwurf::speichern(&datei, &a.plan, &a.stand).unwrap();
        let (_, stand) = entwurf::eigen(&datei).unwrap().unwrap();
        std::fs::remove_file(datei).unwrap();
        let mut erneut = stand.modell.unwrap();
        assert_eq!(erneut.waende[0].oeffnungen[0].bruestung, Some(0.92));
        assert_eq!(
            Index::neu(&erneut).ergebnis(&z).unwrap().status[1],
            Status::Geprueft
        );
        erneut.waende[0].a[0] += 0.02;
        let mut f = Formular::neu(&erneut, &Index::neu(&erneut).ergebnis(&z).unwrap());
        assert!(f.pruefen(&erneut).is_err());
        f.bezug_geprueft = true;
        f.pruefen(&erneut).unwrap();
        assert!(f.bestaetigen(&m).is_err());
    }
}

#[cfg(test)]
impl crate::spatial::Survey {
    pub(crate) fn messbuch_mobil_probe(&self) {
        let (_, mut stand) = crate::entwurf::atelierhaus().unwrap();
        let m = stand.modell.take().unwrap();
        let z = Ziel::Oeffnung("W12".into(), "F120".into());
        let nachbar = Ziel::Oeffnung("W12".into(), "F121".into());
        let auftrag = self.auftrag_zeichnung(&m, &z).unwrap();
        let anderer = self.auftrag_zeichnung(&m, &nachbar).unwrap();
        assert!(self.mobilwerte(&anderer).unwrap().is_none());
        let (b, w, spur) = self.mobilwerte(&auftrag).unwrap().unwrap();
        assert_eq!((w.messung, w.kontrolle), (Some(0.9), Some(0.902)));
        let index = Index::neu(&m);
        let mut f = Formular::neu(&m, &index.ergebnis(&z).unwrap());
        f.text.bruestung(&b, &w, spur);
        f.text.einzel[1].as_mut().unwrap().mm[2] = "5".into();
        f.pruefen(&m).unwrap();
        let mut neu = f.bestaetigen(&m).unwrap();
        self.mobilvorschau(&neu).unwrap();
        let mut erwartet = m.waende.clone();
        let w = erwartet.iter_mut().find(|w| w.id == "W12").unwrap();
        w.oeffnungen
            .iter_mut()
            .find(|o| o.id == "F120")
            .unwrap()
            .bruestung = Some(0.9);
        assert_eq!(neu.waende, erwartet);
        let ix = Index::neu(&neu);
        let status = ix.ergebnis(&z).unwrap().status[1];
        assert_eq!(status, Status::Geprueft);
        stand.fach.survey = self.clone();
        stand.modell = Some(neu.clone());
        let path =
            std::env::temp_dir().join(format!("f120-mobil-{}.survey.json", std::process::id()));
        crate::entwurf::speichern(&path, &neu.plan(), &stand).unwrap();
        let (_, s) = crate::entwurf::eigen(&path).unwrap().unwrap();
        assert_eq!(s.modell.as_ref().unwrap().messbuch, neu.messbuch);
        std::fs::remove_file(path).unwrap();
        let mut alt = neu.clone();
        alt.waende
            .iter_mut()
            .find(|w| w.id == "W12")
            .unwrap()
            .oeffnungen[0]
            .ab += 0.1;
        assert!(self.mobilvorschau(&alt).is_err());
        let ohne = crate::spatial::Survey::default();
        assert!(ohne.pruefe_mobilmasse(&neu).is_err());
        ohne.aktualisiere_mobilmasse(&mut neu);
        assert_eq!(
            Index::neu(&neu).ergebnis(&z).unwrap().status[1],
            Status::Veraendert
        );
        self.aktualisiere_mobilmasse(&mut neu);
        assert_eq!(Index::neu(&neu).ergebnis(&z).unwrap().status[1], status);
    }
}
