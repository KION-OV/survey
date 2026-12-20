//! Sichtbefund und Messnachweis sind verschiedene Aussagen. Diese Farben
//! gehören nur zur Prüfung. Sie werden weder in die Geometrie noch in den
//! PLAN-Entwurf oder die Sonnenstudie geschrieben.
use super::*;
use crate::atelier::sichtluecken::Status;
use crate::atelier::{abgleich::darstellung, Oeffnung, Wand};

pub(crate) const LUECKE: Color32 = Color32::from_rgb(176, 65, 112);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stand {
    Offen,
    Annahme,
    Sichtbar,
    Aufmass,
    Geaendert,
    Ungeprueft,
}
impl Stand {
    pub fn farbe(self) -> Color32 {
        match self {
            Self::Offen => Color32::from_rgb(233, 135, 32),
            Self::Annahme => Color32::from_rgb(128, 96, 189),
            Self::Sichtbar => Color32::from_rgb(0, 141, 163),
            Self::Aufmass => Color32::from_rgb(43, 142, 88),
            Self::Geaendert => Color32::from_rgb(202, 60, 67),
            Self::Ungeprueft => Color32::from_rgb(92, 109, 130),
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Self::Offen => "Offen",
            Self::Annahme => "Annahme",
            Self::Sichtbar => "Form sichtbar",
            Self::Aufmass => "Aufmaß",
            Self::Geaendert => "Geändert",
            Self::Ungeprueft => "Ohne Befund",
        }
    }
    pub fn fuer(m: &Modell, w: &Wand, o: &Oeffnung) -> Option<Self> {
        let v = m.fensterpruefung(&o.id);
        if v.is_none()
            && o.art != "Fenster"
            && !matches!(darstellung(m, w, o).as_str(), "Glas" | "Fenster")
        {
            return None;
        }
        Some(match v {
            Some(e) if e.feld_veraendert(m, &o.id) => Self::Geaendert,
            Some(e) => match e.befund.as_str() {
                "sichtbar" => Self::Sichtbar,
                "Annahme" => Self::Annahme,
                "Aufmaß" => Self::Aufmass,
                _ => Self::Offen,
            },
            None => Self::Ungeprueft,
        })
    }
    pub fn beschreibung(self, m: &Modell, w: &Wand, o: &Oeffnung) -> String {
        let h = o
            .bruestung
            .map_or_else(|| "offen".into(), |z| format!("{z:.3} {}", m.einheit));
        let bilder = m
            .fensterpruefung(&o.id)
            .map(|p| {
                p.bilder
                    .iter()
                    .map(|n| format!(" #{n}"))
                    .collect::<String>()
            })
            .unwrap_or_default();
        format!(
            "{} · {} · {} · {} · Unterkante {h} · {}{bilder}",
            o.id,
            o.art,
            w.id,
            m.ebenen[w.ebene].name,
            self.text()
        )
    }
}
pub(super) fn sichtbar(m: &Modell, s: &mut Szene, info: &mut relief::Hinweis, b: &Blatt) {
    let mut farben = std::collections::BTreeMap::new();
    for (i, w) in m.waende.iter().enumerate() {
        for (j, o) in w.oeffnungen.iter().enumerate() {
            let Some(status) = Stand::fuer(m, w, o) else {
                continue;
            };
            let id = OEFFNUNG + i * 1024 + j;
            farben.insert(id, (status.farbe(), b.wand == Some(i) && b.loch == Some(j)));
            info.fenster.insert(id, status.beschreibung(m, w, o));
        }
    }
    let mut luecken = std::collections::BTreeMap::new();
    for (i, w) in m.waende.iter().enumerate() {
        if let Some(v) = m.luecke(&w.id) {
            let status = v.status(m);
            if status == Status::Geklaert {
                continue;
            }
            info.fenster
                .insert(i, format!("{} · {} · {}", w.id, status.text(), v.blick));
            let farbe = if status == Status::Geaendert {
                Stand::Geaendert.farbe()
            } else {
                LUECKE
            };
            luecken.insert(
                i,
                if b.wand == Some(i) && b.loch.is_none() {
                    farbe.gamma_multiply(0.7)
                } else {
                    farbe
                },
            );
        }
    }
    info.text = format!(
        "{} Fenster und Glastüren · Form und Unterkante prüfen",
        farben.len()
    );
    if !luecken.is_empty() {
        info.text = format!(
            "{} Felder · {} Wände zur Nachaufnahme",
            farben.len(),
            luecken.len()
        );
        info.zusatz = "Farbige Wände anklicken · Hier könnten noch Öffnungen fehlen".into();
    } else {
        info.zusatz =
            "Vorgesetzte Details ausgeblendet · Fenster für Belege und Korrektur anklicken".into();
    }
    // Die Markierung bleibt auch hinter einer geschlossenen Markise lesbar.
    s.dreiecke.retain(|d| {
        d.id < DETAIL
            || d.id == DECKE
            || m.ausbau
                .as_ref()
                .and_then(|a| a.details.get(d.id - DETAIL))
                .is_some_and(|obj| obj.art == "Platte" || obj.dach && obj.sonnenschutz.is_none())
    });
    for d in &mut s.dreiecke {
        let c = if let Some((farbe, gewaehlt)) = farben.get(&d.id) {
            if d.material == Material::Glas {
                *farbe
            } else if *gewaehlt {
                Color32::from_rgb(15, 42, 82)
            } else {
                Color32::from_rgb(
                    (farbe.r() as f32 * 0.82) as u8,
                    (farbe.g() as f32 * 0.82) as u8,
                    (farbe.b() as f32 * 0.82) as u8,
                )
            }
        } else if let Some(farbe) = luecken.get(&d.id) {
            *farbe
        } else {
            let g = ((d.roh.r() as u16 + d.roh.g() as u16 + d.roh.b() as u16) / 6 + 116) as u8;
            Color32::from_gray(g)
        };
        d.material = Material::Putz;
        d.roh = c;
        d.farbe = c;
    }
}
