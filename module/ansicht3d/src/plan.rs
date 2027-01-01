//! Adapter für die Anzeige bereits gelesener, vom Host geprüfter PLAN-Stände.
//! Weder Dateizugriff noch Rechteprüfung oder Schreiben in eine KPLAN-Datei.
//! SPDX-License-Identifier: AGPL-3.0-only
use crate::{bau::*, *};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
mod datei;
mod fenster;
mod p27;
pub use fenster::{Fenster, Wahl};
type R<T> = Result<T, String>;
const PLAN: &str = "plan";

/// Geliehene Zeile aus dem geprüften Abbild. Die Datenbank und ihr Journal
/// bleiben ausschließlich im jeweiligen Host.
pub struct Zeile<'a> {
    /// Stabile Objektkennung.
    pub token: &'a str,
    /// Geschossnummer aus der Quelle.
    pub geschoss: u32,
    /// Lokale Nummer innerhalb des Geschosses.
    pub lokal: u32,
    /// PLAN-Objektklasse.
    pub klasse: &'a str,
    /// Optionaler Wandtoken für abhängige Objekte.
    pub wand: Option<&'a str>,
    /// JSON-Nutzdaten der Zeile als UTF-8.
    pub daten: &'a [u8],
}
#[derive(Clone, Debug, Default)]
/// Ladezustand eines Abbilds. Auch ein Ladefehler bleibt bis zum Austausch erhalten.
pub struct Grundlage(Option<Result<Arc<Gebaeude>, String>>);

#[derive(Debug)]
/// Darstellbarer Ausschnitt des übergebenen Stands.
pub struct Gebaeude {
    /// Gemeinsame Geometrie in rechtshändigen Weltmetern.
    pub paket: Arc<Paket>,
    /// Ordnet den Objektkennungen Geschossindizes zu.
    pub geschosse: BTreeMap<String, usize>,
    /// Einschränkungen der übernommenen Geometrie.
    pub hinweise: Vec<String>,
    umfang: usize,
}
impl Gebaeude {
    /// Maschinenlesbarer Abgleich der Geometrie, Ebenen und Quellbezüge
    /// zwischen Programmen. Keine Namen, Dateipfade oder Geometrie ausgeben.
    pub fn pruefbericht(&self) -> Result<serde_json::Value, String> {
        use sha2::{Digest, Sha256};
        self.paket.pruefen()?;
        let mut hash = Sha256::new();
        serde_json::to_writer(&mut hash, &(&*self.paket, &self.geschosse))
            .map_err(|e| format!("3D-Abgleich fehlgeschlagen · {e}"))?;
        let objekte = &self.paket.objekte;
        Ok(serde_json::json!({
            "schema":self.paket.schema,
            "version":env!("CARGO_PKG_VERSION"),
            "sha256":format!("{:x}",hash.finalize()),
            "objekte":objekte.len(),
            "dreiecke":objekte.iter().map(|o|o.dreiecke.len()).sum::<usize>(),
            "linien":objekte.iter().map(|o|o.linien.len()).sum::<usize>(),
            "punkte":objekte.iter().map(|o|o.punkte.len()).sum::<usize>(),
            "hinweise":self.hinweise.len()
        }))
    }
    pub(super) fn neu(stand: Stand) -> Self {
        let mut paket = Paket::default();
        paket.staende.insert(PLAN.into(), stand);
        Self {
            paket: Arc::new(paket),
            geschosse: BTreeMap::new(),
            hinweise: Vec::new(),
            umfang: 0,
        }
    }
    /// Quellstand des PLAN-Abbilds.
    pub fn stand(&self) -> &Stand {
        &self.paket.staende[PLAN]
    }
    fn push(&mut self, o: Objekt, geschoss: usize) -> R<()> {
        if o.dreiecke.is_empty() && o.linien.is_empty() && o.punkte.is_empty() {
            return Ok(());
        }
        // Bereits beim Aufbau begrenzen. Ein einzelner Kreis oder eine
        // ausgesparte Platte erzeugt viele Elemente aus einer PLAN-Zeile.
        let n = self
            .umfang
            .saturating_add(o.dreiecke.len())
            .saturating_add(o.linien.len())
            .saturating_add(o.punkte.len());
        if n > MAX_ELEMENTE || self.paket.objekte.len() >= MAX_OBJEKTE {
            return Err("Die Geometrie ist für die interaktive Ansicht zu groß.".into());
        }
        self.umfang = n;
        let k = &o.kennung;
        if self.geschosse.insert(k.id.clone(), geschoss).is_some() {
            return Err(format!(
                "Doppelte Objektkennung im Gebäudemodell · {}",
                k.id
            ));
        }
        Arc::make_mut(&mut self.paket).objekte.push(o);
        Ok(())
    }
    fn fertig(self) -> R<Arc<Self>> {
        if self.paket.objekte.is_empty() {
            return Err(self.hinweise.first().cloned().unwrap_or_else(|| {
                "Keine räumlich darstellbaren Bauteile im geöffneten Stand.".into()
            }));
        }
        self.paket.pruefen()?;
        Ok(Arc::new(self))
    }
}
pub(super) fn objekt(token: &str, titel: &str, layer: &str) -> Objekt {
    Objekt::neu(Kennung {
        layer: layer.into(),
        id: token.into(),
        gruppe: token.into(),
        titel: titel.into(),
        bezuege: vec![Bezug {
            stand: PLAN.into(),
            quelle: Quelle::Plan {
                token: token.into(),
            },
        }],
    })
}
impl Grundlage {
    /// Erst nach Prüfung des Formats, der Revision und der Zugriffsrechte
    /// aufrufen. Ein Fehler im Viewer blockiert nicht den 2D-Arbeitsplatz.
    pub fn kplan<'a>(
        kopf: &[u8],
        zeilen: impl IntoIterator<Item = Zeile<'a>>,
        nummer: u64,
        pruefwert: &str,
    ) -> Self {
        Self(Some(datei::erzeugen(kopf, zeilen, nummer, pruefwert)))
    }
    /// Lokales, ausdrücklich synthetisches Strukturbeispiel der Fachprogramme.
    pub fn beispiel(json: &str) -> Self {
        Self(Some(p27::erzeugen(json)))
    }
    /// Wahr nach einem Ladeversuch, auch bei Fehlern.
    pub fn vorhanden(&self) -> bool {
        self.0.is_some()
    }
    /// Liefert den aufgebauten Ausschnitt oder den gespeicherten Ladefehler.
    pub fn gebaeude(&self) -> R<&Gebaeude> {
        match &self.0 {
            Some(Ok(g)) => Ok(g),
            Some(Err(e)) => Err(e.clone()),
            None => Err("Für diesen lokalen Entwurf liegt kein PLAN-Modell vor.".into()),
        }
    }
    /// Vergleicht den tatsächlichen geöffneten Stand vor dem Aufbau und
    /// jeder späteren Auswahl mit dem beim Laden übernommenen Quellbezug.
    pub fn abgleichen(
        &self,
        projekt: &str,
        modell: &str,
        revision: &str,
        pruefwert: &str,
    ) -> R<&Gebaeude> {
        let g = self.gebaeude()?;
        let s = g.stand();
        if s.projekt != projekt
            || s.modell != modell
            || s.revision != revision
            || s.pruefwert != pruefwert
        {
            return Err("Der PLAN-Stand hat sich geändert. Bitte öffne das Modell erneut.".into());
        }
        Ok(g)
    }
}
