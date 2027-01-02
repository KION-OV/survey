//! Bedienung der Teile, für die das bestehende Aufmaßformat lokale
//! Listenpositionen kennt. Der Projektbaum erzeugt keine Objektkennungen.
use super::{navigation::Objekt, *};
use crate::atelier::{messbuch::Index, zeichnung::Bestandsteil as Teil};

pub(super) fn teile(m: &Modell) -> impl Iterator<Item = Teil> + '_ {
    (0..m.raeume.len())
        .map(Teil::Raum)
        .chain((0..m.flaechen.len()).map(Teil::Platte))
        .chain((0..m.teilgeschosse.len()).map(Teil::Teilgeschoss))
        .chain((0..m.treppen.len()).map(Teil::Treppe))
        .chain(m.daecher.iter().enumerate().flat_map(|(i, d)| {
            std::iter::once(Teil::Dach(i))
                .chain((0..d.oeffnungen.len()).map(move |k| Teil::Dachfenster(i, k)))
        }))
        .chain((0..m.ausbau.as_ref().map_or(0, |a| a.details.len())).map(Teil::Ausbau))
}

pub(super) fn zeile(m: &Modell, t: Teil, buch: Option<&Index<'_>>) -> Option<Objekt> {
    let (art, name, breite, dicke) = match t {
        Teil::Raum(i) => {
            let r = m.raeume.get(i)?;
            (
                if r.raumtext() { "Raum" } else { "Beschriftung" },
                r.name.clone(),
                None,
                None,
            )
        }
        Teil::Platte(i) => {
            let p = m.flaechen.get(i)?;
            ("Platte", p.name.clone(), None, p.dicke)
        }
        Teil::Teilgeschoss(i) => (
            "Teilgeschoss",
            m.teilgeschosse.get(i)?.name.clone(),
            None,
            None,
        ),
        Teil::Treppe(i) => {
            let tr = m.treppen.get(i)?;
            (
                "Treppe",
                format!("Nr. {} · {} Steigungen", i + 1, tr.steigungen),
                Some(tr.breite),
                None,
            )
        }
        Teil::Dach(i) => {
            let d = m.daecher.get(i)?;
            ("Dach", format!("Nr. {} · {}", i + 1, d.art), None, d.dicke)
        }
        Teil::Dachfenster(i, k) => {
            let o = m.daecher.get(i)?.oeffnungen.get(k)?;
            (
                match o.art.as_str() {
                    "" | "Dachfenster" => "Dachfenster",
                    "Gaube" => "Gaubenaussparung",
                    _ => "Dachaussparung",
                },
                format!("Dach {} · Nr. {}", i + 1, k + 1),
                Some(o.b[0] - o.a[0]),
                None,
            )
        }
        Teil::Ausbau(i) => (
            "Ausbau",
            m.ausbau.as_ref()?.details.get(i)?.name.clone(),
            None,
            None,
        ),
    };
    let ebene = t.ebene(m);
    let status = t
        .messziel()
        .and_then(|z| buch?.ergebnis(&z))
        .map(|p| p.stand());
    Some(Objekt {
        id: name,
        teil: Some(t),
        art: art.into(),
        geschoss: ebene.unwrap_or(m.ebenen.len()),
        ebene: ebene
            .and_then(|k| m.ebenen.get(k))
            .map_or_else(|| "Gebäude".into(), |e| e.name.clone()),
        wand: None,
        breite,
        hoehe: None,
        dicke,
        bruestung: None,
        station: None,
        stand: status,
    })
}
pub(super) fn beschreibung(ui: &mut Ui, m: &Modell, t: Teil) {
    if let Some(z) = t.messziel().and_then(|z| Index::neu(m).ergebnis(&z)) {
        let einheit = if m.einheit == "m" { "m" } else { "rel." };
        for (name, wert) in z.ziel.namen().iter().zip(&z.werte) {
            let text = wert.map_or_else(|| "offen".into(), |x| format!("{} {einheit}", zahl(x, 3)));
            textzeile(ui, name, &text);
        }
        if !z.quelle.is_empty() {
            ui.label(RichText::new(z.quelle).size(12.).color(SUB));
        }
    } else {
        match t {
            Teil::Raum(i) => {
                if let Some(r) = m.raeume.get(i) {
                    if let Some(a) = r.flaeche.filter(|_| m.einheit == "m") {
                        textzeile(ui, "Planfläche", &format!("{} m²", zahl(a, 2)));
                    }
                    ui.label(txt("Beschriftung aus dem Aufmaß. Eine Planfläche ist kein unabhängiger Messbeleg."));
                    ui.label(RichText::new(&r.quelle).size(12.).color(SUB));
                }
            }
            Teil::Ausbau(i) => {
                if let Some(d) = m.ausbau.as_ref().and_then(|a| a.details.get(i)) {
                    ui.label(txt(crate::sprache::satz!("{} · Darstellung", d.art)));
                    ui.label(txt(&d.quelle));
                }
            }
            _ => (),
        }
    }
}

impl App {
    pub(super) fn bestand_eigenschaften(
        &mut self,
        ui: &mut Ui,
        m: &mut Modell,
        t: Teil,
        edit: bool,
    ) {
        let Some(z) = zeile(m, t, Some(&Index::neu(m))) else {
            self.platz.blatt.wahl(None, None);
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(format!("{} · {}", z.ebene, z.art)));
            if ui.link(crate::sprache::t("Zum Geschoss")).clicked() {
                self.platz.blatt.wahl(None, None);
            }
        });
        if let Some(stand) = z.stand {
            ui.label(txt(stand.text()).color(super::super::pruefung::farbe(stand)))
                .on_hover_text(stand.schritt());
            if edit
                && ui
                    .add(aktionstaste(crate::sprache::t("Maße prüfen")))
                    .clicked()
            {
                if let Some(ziel) = t.messziel() {
                    self.messen(ziel);
                }
                return;
            }
        }
        if !self.ordnung.detail {
            ui.collapsing(crate::sprache::t("Werte und Belege"), |ui| {
                beschreibung(ui, m, t)
            });
        }
        ui.separator();
        ui.push_id((m.id.clone(), t), |ui| {
            ui.add_enabled_ui(edit, |ui| match t {
                Teil::Raum(i) => formen::raum(ui, &mut m.raeume[i]),
                Teil::Platte(i) => formen::platte(ui, &mut m.flaechen[i]),
                Teil::Teilgeschoss(i) => formen::teil(ui, &mut m.teilgeschosse[i]),
                Teil::Treppe(i) => formen::treppe(ui, &mut m.treppen[i]),
                Teil::Dach(i) => formen::dach(ui, &mut m.daecher[i]),
                Teil::Dachfenster(i, k) => formen::ausschnitt(ui, &mut m.daecher[i].oeffnungen[k]),
                Teil::Ausbau(_) => ausbau::inhalt(ui, m, &mut self.platz.blatt),
            });
        });
    }
}
