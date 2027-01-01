//! Gerade und gebogene Rundstäbe mit Bauteilflächen für große Modelle. Alle Längen sind Meter.
//!
//! Jeder Host ordnet einer vom Fachmodell vergebenen Stabnummer seinen eigenen
//! Quellbezug zu. Pro geprüftem Modellstand einen neuen [`Bestand`] anlegen.
//! Die räumlichen Blöcke können z. B. Deckenfelder eines Geschosses sein.
//! Der feste Rahmen hält Kamera und lokalen Ursprung während des Ladens stabil.
//! SPDX-License-Identifier: AGPL-3.0-only
use crate::{abstand, grenzen, minus, norm, welt, Blick, Camera, Herkunft, Punkt, Rgb, Schnitt, V};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
mod raum;
pub use raum::Kasten;
mod pruefung;
pub use pruefung::{Befund, Pruefbericht};
mod biegung;
pub use biegung::Biegestab;
use biegung::{Kontur, Rahmen};
mod fenster;
#[cfg(feature = "gpu")]
mod geraet;
mod raster;
pub use fenster::{StabAktion, StabViewer};
pub use raster::{StabBild, StabTreffer};

/// Gerade Zylinderachse mit flachen Enden. Jeder Eintrag ergibt eine GPU-Instanz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stab {
    /// Dauerhafte Nummer innerhalb des Modellstands. Null ist für Hintergrund reserviert.
    pub id: u32,
    /// Anfang und Ende in rechtshändigen Weltkoordinaten, Z nach oben.
    pub achse: [Punkt; 2],
    /// Radius in Metern.
    pub radius: f32,
    /// Grundfarbe in sRGB.
    pub farbe: Rgb,
}

/// Austauschbare räumliche Einheit mit konservativer Hülle und eigener GPU-Geometrie.
#[derive(Debug)]
pub struct Block {
    nummer: u32,
    inhalt: Inhalt,
    radius: f32,
    min: Punkt,
    max: Punkt,
}
impl Block {
    /// Prüft bis zu 16 384 Instanzen. Für wirksame Ausblendung kurze räumlich
    /// benachbarte Gruppen bilden. Ein Block darf mehrere Durchmesser enthalten.
    pub fn neu(nummer: u32, daten: Vec<Stab>) -> Result<Self, String> {
        if daten.is_empty() || daten.len() > 16384 {
            return Err("Ein Block benötigt 1 bis 16 384 Stäbe.".into());
        }
        let mut ids = HashSet::with_capacity(daten.len());
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for s in &daten {
            let r = f64::from(s.radius);
            let [a, b] = s.achse;
            if s.id == 0
                || !ids.insert(s.id)
                || !r.is_finite()
                || r <= 0.
                || norm(minus(a, b)) < 1e-6
            {
                return Err(format!(
                    "Stab {} hat eine ungültige Kennung, Länge oder einen ungültigen Radius.",
                    s.id
                ));
            }
            for p in s.achse {
                for j in 0..3 {
                    if !p[j].is_finite() {
                        return Err("Stabkoordinate ist nicht endlich.".into());
                    }
                    min[j] = min[j].min(p[j] - r);
                    max[j] = max[j].max(p[j] + r);
                }
            }
        }
        let radius = daten.iter().map(|s| s.radius).fold(0., f32::max);
        Ok(Self {
            nummer,
            inhalt: Inhalt::Gerade(daten),
            min,
            max,
            radius,
        })
    }
}

mod block;
pub use block::Bauteil;
use block::Inhalt;

/// Ein Modell mit konstantem Bezugsrahmen und direktem Zugriff über Objektnummern.
pub struct Bestand {
    min: Punkt,
    max: Punkt,
    mitte: Punkt,
    rahmen: [V; 8],
    mass: f32,
    kasten: Option<Kasten>,
    glas: HashSet<u32>,
    huellen: HashMap<u32, Vec<(u32, std::sync::Weak<Block>)>>,
    licht: bool,
    direkt: bool,
    marken: HashMap<u32, Arc<HashMap<u32, Rgb>>>,
    bloecke: BTreeMap<u32, Arc<Block>>,
    objekt: HashMap<u32, (u32, usize)>,
    ausgeblendet: HashSet<u32>,
    einzeln: Option<u32>,
    kennfarben: bool,
    stand: Arc<()>,
}
impl Bestand {
    /// Erstellt ein leeres Modell. Die Grenzen müssen die Achsen samt
    /// Radiusreserve in allen Richtungen umfassen.
    pub fn neu(min: Punkt, max: Punkt) -> Result<Self, String> {
        if (0..3).any(|j| {
            min[j] >= max[j]
                || !min[j].is_finite()
                || !max[j].is_finite()
                || min[j] < -1e9
                || max[j] > 1e9
        }) {
            return Err("Ungültige Weltgrenzen des Stabmodells.".into());
        }
        let (mitte, _mass) = grenzen([min, max].into_iter());
        let rahmen = std::array::from_fn(|i| {
            welt(
                std::array::from_fn(|j| if i & (1 << j) == 0 { min[j] } else { max[j] }),
                mitte,
            )
        });
        Ok(Self {
            min,
            max,
            mitte,
            rahmen,
            mass: _mass as f32,
            kasten: None,
            glas: HashSet::new(),
            huellen: HashMap::new(),
            licht: false,
            direkt: false,
            marken: HashMap::new(),
            bloecke: BTreeMap::new(),
            objekt: HashMap::new(),
            ausgeblendet: HashSet::new(),
            einzeln: None,
            kennfarben: false,
            stand: Arc::new(()),
        })
    }
    /// Fügt einen Block ein oder ersetzt nur den gleich nummerierten Block.
    /// Bei ungültigen Grenzen oder fremden IDs bleibt der alte Stand erhalten.
    pub fn setzen(&mut self, block: Block) -> Result<(), String> {
        if (0..3).any(|j| block.min[j] < self.min[j] || block.max[j] > self.max[j]) {
            return Err("Stabblock außerhalb des Modellrahmens.".into());
        }
        let nr = block.nummer;
        for i in 0..block.len() {
            let id = block.id(i);
            if self.objekt.get(&id).is_some_and(|(b, _)| *b != nr) {
                return Err(format!(
                    "Objekt {id} gehört bereits zu einem anderen Block."
                ));
            }
        }
        let kurz =
            |s: &Stab| (welt(s.achse[0], self.mitte) - welt(s.achse[1], self.mitte)).len() == 0.;
        let ungenau = match &block.inhalt {
            Inhalt::Gerade(st) => st.iter().any(kurz),
            Inhalt::Gebogen(st, _) => st.iter().any(|k| {
                let mut fehler = false;
                k.teile(false, |s, _| fehler |= kurz(&s));
                fehler
            }),
            Inhalt::Flaechen(_) => false,
        };
        if ungenau {
            return Err("Der Modellrahmen ist für diese Stablänge zu groß.".into());
        }
        if let Some(alt) = self.bloecke.get(&nr) {
            for i in 0..alt.len() {
                self.objekt.remove(&alt.id(i));
            }
        }
        for i in 0..block.len() {
            self.objekt.insert(block.id(i), (nr, i));
        }
        self.marken.remove(&nr);
        if !matches!(block.inhalt, Inhalt::Flaechen(_)) {
            self.glas.remove(&nr);
        }
        self.huellen.remove(&nr);
        self.bloecke.insert(nr, Arc::new(block));
        self.stand = Arc::new(());
        Ok(())
    }
    /// Entfernt Geometrie, Zuordnung und Filterstatus eines Blocks.
    pub fn entfernen(&mut self, nr: u32) -> bool {
        let Some(alt) = self.bloecke.remove(&nr) else {
            return false;
        };
        for i in 0..alt.len() {
            self.objekt.remove(&alt.id(i));
        }
        self.huellen.remove(&nr);
        self.ausgeblendet.remove(&nr);
        self.glas.remove(&nr);
        self.marken.remove(&nr);
        self.stand = Arc::new(());
        true
    }
    /// Schaltet einen geladenen Block ohne Geometrieumbau um. Liefert true bei Änderung.
    pub fn sichtbar(&mut self, nr: u32, an: bool) -> bool {
        if !self.bloecke.contains_key(&nr) {
            return false;
        }
        let wechsel = if an {
            self.ausgeblendet.remove(&nr)
        } else {
            self.ausgeblendet.insert(nr)
        };
        if wechsel {
            self.stand = Arc::new(());
        }
        wechsel
    }
    /// Findet auch verdeckte und ausgeblendete gerade Stäbe ohne geometrische Suche.
    pub fn stab(&self, id: u32) -> Option<&Stab> {
        let (b, i) = self.objekt.get(&id)?;
        let Inhalt::Gerade(st) = &self.bloecke.get(b)?.inhalt else {
            return None;
        };
        Some(&st[*i])
    }
    /// Sucht die vollständige Biegeform einschließlich aller Schenkel.
    pub fn biegestab(&self, id: u32) -> Option<&Biegestab> {
        let (b, i) = self.objekt.get(&id)?;
        let Inhalt::Gebogen(st, _) = &self.bloecke.get(b)?.inhalt else {
            return None;
        };
        Some(&st[*i].stab)
    }
    /// Findet die gemeinsam ausgewählten Dreiecke eines Bauteils.
    pub fn bauteil(&self, id: u32) -> Option<&Bauteil> {
        let (b, i) = self.objekt.get(&id)?;
        let Inhalt::Flaechen(st) = &self.bloecke.get(b)?.inhalt else {
            return None;
        };
        Some(&st[*i])
    }
    fn zentrum(&self, id: u32) -> Option<Punkt> {
        if let Some(s) = self.stab(id) {
            return Some(crate::mitte(s.achse[0], s.achse[1]));
        }
        if let Some(s) = self.biegestab(id) {
            return Some(grenzen(s.punkte.iter().copied()).0);
        }
        self.bauteil(id)
            .map(|s| grenzen(s.dreiecke.iter().flat_map(|t| t.0)).0)
    }
    /// Beschränkt Ausgabe und Auswahl auf eine Nummer, auch aus einem ausgeblendeten
    /// Block. None stellt die Blockfilter wieder her. Eine unbekannte Nummer wird
    /// abgelehnt. Verschwindet der isolierte Stab später, bleibt das Bild leer.
    pub fn isolieren(&mut self, id: Option<u32>) -> Result<(), String> {
        if id.is_some_and(|id| !self.objekt.contains_key(&id)) {
            return Err("Unbekannte Objektnummer.".into());
        }
        if self.einzeln != id {
            self.einzeln = id;
            self.stand = Arc::new(());
        }
        Ok(())
    }
    fn bereich(&self, b: &Block) -> std::ops::Range<usize> {
        if let Some(id) = self.einzeln {
            if let Some(&(nr, i)) = self.objekt.get(&id) {
                if nr == b.nummer {
                    return i..i + 1;
                }
            }
            return 0..0;
        }
        if self.ausgeblendet.contains(&b.nummer) {
            0..0
        } else {
            0..b.len()
        }
    }
    /// Deaktiviert den optionalen GPU-Verdeckungstest für Vergleichsbilder.
    /// Bei false entscheidet der Renderer abhängig von Szene und Gerätefunktionen.
    /// Das CPU-Raster und die Zeigerprobe verwenden immer alle Kandidaten.
    pub fn direkt_zeichnen(&mut self, an: bool) {
        self.direkt = an;
    }
    /// Anzahl der logischen Objekte, einschließlich Bauteilen und ausgeblendeten Blöcken.
    pub fn anzahl(&self) -> usize {
        self.objekt.len()
    }
    /// Diagnosebild mit den unteren 24 Bits der ID als RGB in Little-Endian-Reihenfolge.
    /// Ersetzt Beleuchtung und Hervorhebung. Für den Bildvergleich nur eindeutige
    /// Farben ohne die Hintergrundfarbe [243, 247, 250] einsetzen. Die reguläre
    /// Zeigerprobe und der ID-Puffer behalten immer alle 32 Bits.
    pub fn kennfarben(&mut self, an: bool) {
        if self.kennfarben != an {
            self.kennfarben = an;
            self.stand = Arc::new(());
        }
    }
    /// Stellt die Kamerabasis für die tatsächliche Rastergröße in Pixeln bereit.
    pub fn kamera(&self, blick: Blick, size: [usize; 2]) -> Camera {
        blick.projektion(&self.rahmen, self.mitte, Herkunft::ZOben, size)
    }
    /// Mittelpunkt des festen Bezugsrahmens in Weltmetern.
    pub fn ursprung(&self) -> Punkt {
        self.mitte
    }
    // Bei eingeblendeten Oberflächen würde ein Pixel Mindestbreite
    // eingebettete Stäbe vor der Betondeckung erscheinen lassen.
    fn mit_flaechen(&self) -> bool {
        self.bloecke.values().any(|b| {
            matches!(b.inhalt, Inhalt::Flaechen(_))
                && !self.transparent(b)
                && !self.bereich(b).is_empty()
        })
    }
    // Projektion eines achsenparallelen Quaders durch die absoluten Basisvektoren.
    // Ein Pixel Rand sichert die Mindestbreite der Fernansicht ab.
    fn kandidaten<'a>(
        &'a self,
        c: &'a Camera,
        lo: [f32; 2],
        hi: [f32; 2],
        schnitt: Schnitt,
    ) -> impl Iterator<Item = &'a Arc<Block>> + 'a {
        self.bloecke.values().filter(move |b| {
            if self.bereich(b).is_empty()
                || (schnitt.is_none()
                    && self.kasten.is_none()
                    && self.einzeln.is_none()
                    && self.huellen.get(&b.nummer).is_some_and(|liste| {
                        liste.iter().all(|(nr, w)| {
                            !self.glas.contains(nr)
                                && !self.ausgeblendet.contains(nr)
                                && w.strong_count() > 0
                                && self.bloecke.get(nr).is_some_and(|aktuell| {
                                    std::ptr::eq(w.as_ptr(), Arc::as_ptr(aktuell))
                                })
                        })
                    }))
                || self.kasten.is_some_and(|k| !k.schneidet(b.min, b.max))
                || (abstand(b.min, schnitt) < 0. && abstand(b.max, schnitt) < 0.)
            {
                return false;
            }
            let m = crate::mitte(b.min, b.max);
            let p = c.project(welt(m, self.mitte));
            let h = welt(b.max, m);
            let span = |v: V| h.dot(V(v.0.abs(), v.1.abs(), v.2.abs())) * c.scale + 1.;
            let (x, y) = (span(c.right), span(c.down));
            p.0 + x >= lo[0] && p.0 - x <= hi[0] && p.1 + y >= lo[1] && p.1 - y <= hi[1]
        })
    }
}

/// Begrenzte Übergabe aus einem Hintergrundthread. Beim Verwerfen des
/// Empfängers endet der Produzent nach dem gerade bearbeiteten Block.
#[cfg(not(target_arch = "wasm32"))]
pub struct Ladung(std::sync::mpsc::Receiver<Result<Option<Block>, String>>);
#[cfg(not(target_arch = "wasm32"))]
impl Ladung {
    /// Der Iterator wird auf einem Arbeitsthread ausgewertet. Höchstens zwei
    /// fertige Blöcke warten in der Schlange. Der erste Fehler beendet den Strom.
    pub fn starten(quelle: impl Iterator<Item = Result<Block, String>> + Send + 'static) -> Self {
        Self::gepuffert(quelle, 2)
    }
    /// Wie [`Self::starten`], mit 1 bis 64 vorproduzierten Blöcken. Die
    /// Obergrenze begrenzt den Vorlauf auch bei einem langsamen Fenster.
    pub fn gepuffert(
        quelle: impl Iterator<Item = Result<Block, String>> + Send + 'static,
        vorlauf: usize,
    ) -> Self {
        let (tx, rx) = std::sync::mpsc::sync_channel(vorlauf.clamp(1, 64));
        std::thread::spawn(move || {
            for block in quelle {
                let fehler = block.is_err();
                if tx.send(block.map(Some)).is_err() || fehler {
                    return;
                }
            }
            let _ = tx.send(Ok(None));
        });
        Self(rx)
    }
    /// Übernimmt maximal `budget` Blöcke ohne auf den Produzenten zu warten.
    /// Bei true ist die Ladung abgeschlossen. Nach Abschluss oder Fehler
    /// die Ladung verwerfen. Vorher übernommene Blöcke bleiben erhalten.
    pub fn weiter(&mut self, ziel: &mut Bestand, budget: usize) -> Result<bool, String> {
        use std::sync::mpsc::TryRecvError;
        if budget == 0 {
            return Err("Das Ladebudget muss positiv sein.".into());
        }
        for _ in 0..budget {
            match self.0.try_recv() {
                Ok(Ok(Some(b))) => ziel.setzen(b)?,
                Ok(Ok(None)) => return Ok(true),
                Ok(Err(e)) => return Err(e),
                Err(TryRecvError::Empty) => return Ok(false),
                Err(TryRecvError::Disconnected) => return Err("Stabimport abgebrochen.".into()),
            }
        }
        Ok(false)
    }
}
