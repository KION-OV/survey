//! Messbuch und Rückgabe verwenden dieselbe Bilanz. Die Leiste ändert
//! keine Messreihe und erteilt keine Freigabe.
use super::*;
use crate::atelier::messbuch::{self, Bilanz, Index, Status, Ziel};

#[derive(Clone, Copy)]
enum Gruppe {
    Geprueft,
    Fehlt,
    Kontrolle,
    Konflikt,
    Stand,
    Nachsehen,
}
impl Gruppe {
    fn passt(self, s: Status) -> bool {
        match self {
            Self::Geprueft => s == Status::Geprueft,
            Self::Fehlt => s == Status::Fehlt,
            Self::Kontrolle => matches!(
                s,
                Status::Annahme | Status::Unbelegt | Status::Unsicherheit | Status::Kontrolle
            ),
            Self::Konflikt => s == Status::Konflikt,
            Self::Stand => s == Status::Veraendert,
            Self::Nachsehen => matches!(s, Status::Konflikt | Status::Veraendert),
        }
    }
    fn ziel(self, m: &Modell, aktuell: Option<Ziel>) -> Option<Ziel> {
        let index = Index::neu(m);
        let passt = |z: &Ziel| {
            index
                .ergebnis(z)
                .is_some_and(|p| p.status.iter().any(|s| self.passt(*s)))
        };
        if let Some(Ziel::Wand(id)) = &aktuell {
            if let Some(z) = [
                Ziel::Wand(id.clone()),
                Ziel::Dicke(id.clone()),
                Ziel::Lage(id.clone()),
            ]
            .into_iter()
            .find(passt)
            {
                return Some(z);
            }
        }
        aktuell
            .filter(passt)
            .or_else(|| index.ziele().into_iter().find(passt))
    }
    fn daten(self, b: &Bilanz) -> (&'static str, usize, String, &'static str) {
        match self {
            Self::Geprueft => (
                "Geprüft",
                b.geprueft,
                crate::sprache::satz!("{} von {}", b.geprueft, b.masse),
                "Im Messbuch geprüfte Einzelmaße. Die Übergabe wird getrennt geprüft.",
            ),
            Self::Fehlt => (
                "Maß fehlt",
                b.fehlt,
                b.fehlt.to_string(),
                "Fehlende Modellmaße im Messbuch ergänzen",
            ),
            Self::Kontrolle => (
                "Belege",
                b.ohne_kontrolle,
                crate::sprache::satz!("{} offen", b.ohne_kontrolle),
                "Messbelege, Annahmen, Kontrollmaße oder Unsicherheiten prüfen",
            ),
            Self::Konflikt => (
                "Abweichung",
                b.konflikt,
                b.konflikt.to_string(),
                "Abweichende Messungen und Kontrollen vergleichen",
            ),
            Self::Stand => (
                "Geändert",
                b.veraendert,
                b.veraendert.to_string(),
                "Seit der Messung geänderte Bezüge überprüfen",
            ),
            Self::Nachsehen => (
                "Nachprüfen",
                b.konflikt + b.veraendert,
                (b.konflikt + b.veraendert).to_string(),
                "Abweichungen und geänderte Bezüge überprüfen",
            ),
        }
    }
}
pub(super) struct Uebersicht {
    bilanz: Bilanz,
    aenderung: Option<String>,
}
fn aenderung(m: &Modell, schritt: &Schritt) -> String {
    let Some(alt) = &schritt.vorher.modell else {
        return schritt.titel.clone();
    };
    if m.id != alt.id || m.einheit != alt.einheit {
        return schritt.titel.clone();
    }
    let einheit = if m.einheit == "m" { "m" } else { "rel." };
    let text = |v: Option<f64>| v.map_or_else(|| "offen".into(), |x| zahl(x, 3));
    // Nur einen wirklich identifizierten Wert als Einzeldifferenz zeigen.
    // Bei Sammeländerungen verweist die Leiste auf den ganzen Vorgang.
    if alt.waende.len() != m.waende.len() {
        return schritt.titel.clone();
    }
    let mut neu = None;
    for (a, b) in alt.waende.iter().zip(&m.waende) {
        if a == b {
            continue;
        }
        if a.id != b.id || a.oeffnungen.len() != b.oeffnungen.len() {
            return schritt.titel.clone();
        }
        if a.a != b.a || a.b != b.b || a.dicke != b.dicke || a.hoehe != b.hoehe {
            return schritt.titel.clone();
        }
        for (u, v) in a.oeffnungen.iter().zip(&b.oeffnungen) {
            if u.id != v.id {
                return schritt.titel.clone();
            }
            for (name, x, y) in [
                ("Breite", Some(u.breite), Some(v.breite)),
                ("Höhe", u.hoehe, v.hoehe),
                ("Brüstung", u.bruestung, v.bruestung),
                ("Abstand ab A", Some(u.ab), Some(v.ab)),
            ] {
                if x != y {
                    if neu.is_some() || text(x) == text(y) {
                        return schritt.titel.clone();
                    }
                    neu = Some(format!(
                        "{} · {name} {} → {} {einheit}",
                        v.id,
                        text(x),
                        text(y)
                    ));
                }
            }
        }
    }
    neu.unwrap_or_else(|| schritt.titel.clone())
}

impl App {
    pub(in crate::app) fn verlaufszeile(&self, i: usize) -> String {
        let s = &self.historie[i];
        let stand = self.historie.get(i + 1).map_or(&self.stand, |s| &s.vorher);
        let info = stand.modell.as_ref().map(|m| aenderung(m, s));
        match info.filter(|t| t != &s.titel) {
            Some(t) => format!("{} · {t}", s.titel),
            None => s.titel.clone(),
        }
    }
    pub(super) fn pruefstand(&mut self, c: &Context) {
        let Some(m) = &self.stand.modell else {
            return;
        };
        let platz = c.available_rect();
        if self.ordnung.pruefstand_zu
            || self.platz.agent.vorschau(m).is_some()
            || self.platz.belege.aktiv
            || self.platz.karte.offen
            || platz.width() < 306.
            || platz.height() < 294.
            || (m.waende.is_empty()
                && m.flaechen.is_empty()
                && m.treppen.is_empty()
                && m.daecher.is_empty()
                && m.messbuch.reihen.is_empty())
        {
            return;
        }
        let stand = self.platz.bilanz.get_or_insert_with(|| Uebersicht {
            bilanz: messbuch::zahlen(m),
            aenderung: self.historie.last().map(|s| aenderung(m, s)),
        });
        let hoch = platz.height() >= 521. && platz.width() >= 483.;
        let mut ziel = None;
        let mut schliessen = false;
        let mut verlauf = false;
        TopBottomPanel::bottom("pruefstand")
            .exact_height(if hoch { 65. } else { 41. })
            .frame(weiss(8))
            .show(c, |ui| {
                kompakt(ui);
                ui.spacing_mut().item_spacing = vec2(2., 0.);
                let mut start = ui.max_rect();
                if hoch {
                    let band = Rect::from_min_size(start.min, vec2(start.width(), 23.));
                    ui.painter()
                        .rect_filled(band.expand2(vec2(8., 0.)), 0, PAPER);
                    let name = stand
                        .aenderung
                        .as_deref()
                        .unwrap_or(crate::sprache::t("Messbuch · Einzelmaße der Zeichnung"));
                    let p = ui.painter();
                    let g = p.layout_no_wrap(name.into(), FontId::proportional(12.), SUB);
                    p.with_clip_rect(Rect::from_min_max(band.min, band.max - vec2(86., 0.)))
                        .galley(band.left_center() + vec2(5., -g.size().y * 0.5), g, SUB);
                    p.text(
                        band.right_center() - vec2(5., 0.),
                        Align2::RIGHT_CENTER,
                        crate::sprache::t("Verlauf"),
                        sem(12.),
                        TEAL,
                    );
                    let a = ui.interact(band, ui.id().with("Verlauf"), Sense::click());
                    if a.has_focus() {
                        p.rect_stroke(band, 3, Stroke::new(1.0_f32, TEAL), StrokeKind::Inside);
                    }
                    verlauf = access(a, crate::sprache::t("Verlauf"), None)
                        .on_hover_text(crate::sprache::satz!("{name} · Verlauf öffnen"))
                        .clicked();
                    start.min.y += 24.;
                }
                use Gruppe::*;
                let gruppen: &[Gruppe] = if start.width() > 541. {
                    &[Geprueft, Fehlt, Kontrolle, Konflikt, Stand]
                } else {
                    &[Geprueft, Fehlt, Kontrolle, Nachsehen]
                };
                let breite = (start.width() - 24.) / gruppen.len() as f32;
                for (i, &gruppe) in gruppen.iter().enumerate() {
                    let (name, n, text, hint) = gruppe.daten(&stand.bilanz);
                    let (name, hint) = (crate::sprache::t(name), crate::sprache::t(hint));
                    let r = Rect::from_min_size(
                        start.min + vec2(breite * i as f32, 0.),
                        vec2(breite, start.height()),
                    );
                    let a = ui.interact(
                        r,
                        ui.id().with(i),
                        if n == 0 {
                            Sense::hover()
                        } else {
                            Sense::click()
                        },
                    );
                    let p = ui.painter_at(r);
                    if n > 0 && (a.hovered() || a.has_focus()) {
                        p.rect_filled(r.shrink(1.), 5, SOFT);
                    }
                    let x = r.left() + 4.;
                    p.text(
                        pos2(x, r.top() + 3.),
                        Align2::LEFT_TOP,
                        name,
                        sem(11.5),
                        SUB,
                    );
                    let col = match gruppe {
                        Geprueft => INK,
                        _ if n == 0 => SUB,
                        Konflikt | Stand | Nachsehen => RED,
                        _ => WARNUNG,
                    };
                    p.text(
                        pos2(x, r.bottom() - 3.),
                        Align2::LEFT_BOTTOM,
                        text.clone(),
                        sem(if breite < 89. { 11. } else { 13. }),
                        col,
                    );
                    let a = access(a, &format!("{name} · {text}"), None).on_hover_text(hint);
                    #[cfg(test)]
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(Id::new(("Prüfstand", name)), r));
                    if a.clicked() && n > 0 {
                        ziel = Some(gruppe);
                    }
                }
                let r =
                    Rect::from_center_size(start.right_center() - vec2(11., 0.), vec2(22., 27.));
                schliessen = ui
                    .put(r, Button::new("×").frame(false))
                    .on_hover_text(crate::sprache::t(
                        "Schließen · über Fachansichten wieder einblenden",
                    ))
                    .clicked();
            });
        if schliessen {
            self.ordnung.pruefstand_zu = true;
        }
        if let Some(gruppe) = ziel {
            let b = &self.platz.blatt;
            let aktuell = b
                .objekt(m)
                .map(|w| {
                    b.loch.and_then(|k| w.oeffnungen.get(k)).map_or_else(
                        || Ziel::Wand(w.id.clone()),
                        |o| Ziel::Oeffnung(w.id.clone(), o.id.clone()),
                    )
                })
                .or_else(|| b.bestandsteil()?.messziel());
            if let Some(z) = gruppe.ziel(m, aktuell) {
                self.messen(z);
            }
        } else if verlauf {
            self.weg(Seite::Verlauf);
        }
    }
}
