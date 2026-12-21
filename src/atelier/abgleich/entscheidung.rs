//! Vorschläge werden auf einer Kopie berechnet. Nur der bestätigte Schritt
//! geht in das linke Aufmaß ein. Die Quelldatei ist dabei nie ein Schreibziel.
use super::passpunkte::{belegt, Einpassung};
use super::{
    liste, zuordnen, Abgleich, Bezugspaar, Deserialize, Eingabe, Modell, Oeffnung, Paar, Serialize,
    Wand,
};
use crate::atelier::messbuch::{Index, Methode, Status, Ziel};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stand {
    id: String,
    name: String,
    einheit: String,
    herkunft: String,
    lauf: String,
    revision: String,
}

fn hash(wert: &impl Serialize) -> Result<String, String> {
    let daten = serde_json::to_vec(wert).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", Sha256::digest(daten)))
}

impl Stand {
    fn neu(m: &Modell) -> Result<Self, String> {
        // Ein Protokolleintrag allein darf seine eigene Revision nicht entwerten.
        let mut ohne = m.clone();
        ohne.bezugspaare.clear();
        Ok(Self {
            id: m.id.clone(),
            name: m.name.clone(),
            einheit: m.einheit.clone(),
            herkunft: m.herkunft.clone(),
            lauf: m.lauf.clone(),
            revision: hash(&ohne)?,
        })
    }

    fn gueltig(&self) -> bool {
        !self.id.trim().is_empty()
            && !self.name.trim().is_empty()
            && matches!(self.einheit.as_str(), "m" | "relativ")
            && pruefwert(&self.revision)
    }
}

fn pruefwert(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub(crate) enum Mass {
    Breite,
    Hoehe,
    Bruestung,
}

impl Mass {
    fn spalte(self) -> usize {
        match self {
            Self::Bruestung => 1,
            Self::Breite => 2,
            Self::Hoehe => 3,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Breite => "Breite",
            Self::Hoehe => "Höhe",
            Self::Bruestung => "Brüstung",
        }
    }

    fn lesen(self, o: &Oeffnung) -> Option<f64> {
        match self {
            Self::Breite => Some(o.breite),
            Self::Hoehe => o.hoehe,
            Self::Bruestung => o.bruestung,
        }
    }

    fn setzen(self, o: &mut Oeffnung, wert: Option<f64>) -> Result<(), String> {
        if !self.gueltig(wert) {
            return Err(format!("{} · Ungültiges Fenstermaß.", self.name()));
        }
        match self {
            Self::Breite => o.breite = wert.ok_or("Die Breite fehlt.")?,
            Self::Hoehe => o.hoehe = wert,
            Self::Bruestung => o.bruestung = wert,
        }
        Ok(())
    }

    fn gueltig(self, wert: Option<f64>) -> bool {
        match wert {
            Some(x) => {
                x.is_finite() && x <= 100_000. && (x > 0. || self == Self::Bruestung && x == 0.)
            }
            None => self != Self::Breite,
        }
    }

    pub fn ziel(self, paar: &Paar) -> Option<f64> {
        match self {
            Self::Breite => Some(paar.rechts.breite),
            Self::Hoehe => paar.rechts.hoehe,
            // Nicht die fremde lokale Brüstung kopieren. Der rechte
            // Fußpunkt kann auch bei gleichen Geschossnamen anders liegen.
            Self::Bruestung => Some(paar.rechts.lokale_unterkante_m? - paar.links.lokaler_fuss_m?),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Korrektur {
    wand: String,
    fenster: String,
    anker: String,
    quellwand: String,
    quellfenster: String,
    quelle: String,
    beleg: String,
    mass: Mass,
    vorher_m: Option<f64>,
    nachher_m: f64,
    quellwert: f64,
    fuss_m: [f64; 2],
    abstand_m: f64,
}

fn anker(m: &Modell, w: &Wand, o: &Oeffnung) -> Result<String, String> {
    // Fremde Felder und die beiden anderen Maße sind keine Rücknahmesperre.
    hash(&(
        &m.id,
        &m.einheit,
        &w.id,
        w.a,
        w.b,
        &w.staffel,
        &m.ebenen[w.ebene].name,
        m.wandfuss(w),
        &o.id,
        &o.art,
        o.ab,
        &o.weiter_in,
    ))
}

fn meter(v: Option<f64>) -> String {
    v.map_or_else(|| "offen".into(), |x| format!("{x:.4} m"))
}

impl Bezugspaar {
    pub fn passt_zu(&self, a: &Modell, b: &Modell) -> bool {
        self.links.id == a.id && self.rechts.id == b.id
    }

    pub fn aktuell(&self, a: &Modell, b: &Modell) -> bool {
        self.passt_zu(a, b)
            && Stand::neu(a).is_ok_and(|s| s == self.links)
            && Stand::neu(b).is_ok_and(|s| s == self.rechts)
    }

    pub fn revisionen(&self) -> [&str; 2] {
        [&self.links.revision, &self.rechts.revision]
    }

    pub fn nachweis(&self) -> String {
        let e = &self.eingabe;
        let mut zeilen = Vec::new();
        for s in [&self.links, &self.rechts] {
            let lauf = if s.lauf.is_empty() {
                String::new()
            } else {
                format!(" · Lauf {}", s.lauf)
            };
            zeilen.push(format!(
                "{} · {} · {} · {}{lauf}",
                s.name, s.id, s.einheit, s.herkunft
            ));
        }
        zeilen.push(format!(
            "Höhenmarke {} ↔ {} · {}",
            e.hoehen[0], e.hoehen[1], e.hoehenbeleg
        ));
        if let Some(s) = &e.strecke {
            zeilen.push(format!(
                "Strecke {} – {} · {} m · {}",
                s.von, s.bis, s.laenge_m, s.beleg
            ));
        }
        if let Ok(fit) = e.rechnen([&self.links.einheit, &self.rechts.einheit]) {
            let ergebnis = if fit.eingehalten(e.grenze_m) {
                "eingehalten"
            } else {
                "überschritten"
            };
            zeilen.push(format!("Prüfgrenze {:.1} mm {ergebnis} · Suchradius {} m · Maximaler Passfehler {:.1} mm · Kontrolle {:.1} mm",
                e.grenze_m*1000.,e.radius_m,fit.max_pass*1000.,fit.max_kontrolle*1000.));
            for (p, d) in e.punkte.iter().zip(fit.rest) {
                zeilen.push(format!(
                    "{} {} · {:?} ↔ {:?} · Δ XYZ {:.1} mm · {}",
                    if p.kontrolle {
                        "Kontrolle"
                    } else {
                        "Passpunkt"
                    },
                    p.kennung,
                    p.links,
                    p.rechts,
                    super::passpunkte::laenge(d) * 1000.,
                    p.beleg
                ));
            }
        }
        if let Some(k) = &self.korrektur {
            zeilen.push(format!("Quellmaß {} {} · Fußpunkte im Vergleich {:+.4} und {:+.4} m · Abstand der Mitten {:.1} mm",
                k.quellwert,self.rechts.einheit,k.fuss_m[0],k.fuss_m[1],k.abstand_m*1000.));
        }
        if let Some(s) = &self.zurueckgenommen_in {
            zeilen.push(format!("Zurückgenommen in Stand {s}"));
        }
        zeilen.join("\n")
    }

    pub fn ruecknehmbar(&self) -> bool {
        self.korrektur.is_some() && self.zurueckgenommen_in.is_none()
    }

    pub fn beschreibung(&self) -> String {
        let v = format!(
            "{} · {} ↔ {} · {}",
            self.links.name, self.eingabe.geschosse[0], self.rechts.name, self.eingabe.geschosse[1]
        );
        if let Some(k) = &self.korrektur {
            format!(
                "{} / {} ← {} / {} · {} von {} auf {}{}\n{v}\n{} · {}",
                k.wand,
                k.fenster,
                k.quellwand,
                k.quellfenster,
                k.mass.name(),
                meter(k.vorher_m),
                meter(Some(k.nachher_m)),
                if self.ruecknehmbar() {
                    " · Vorschlag"
                } else {
                    " · zurückgenommen"
                },
                k.quelle,
                k.beleg
            )
        } else {
            format!("{v} · {} Punktpaare", self.eingabe.punkte.len())
        }
    }

    fn vermerk(&self, k: &Korrektur, i: usize) -> (String, String) {
        // Name, Fundstelle und Originalkennung bleiben im lokalen Nachweis.
        let text = format!(
            "Modellvorschlag Nr. {} · {} · Quellstand {}",
            i + 1,
            k.mass.name(),
            &self.rechts.revision[..12]
        );
        (format!("{text} | "), format!("{text} · Am Bau prüfen."))
    }
}

fn original(q: &str) -> String {
    // Mehrere Zeitabschnitte desselben Videos und umbenannte Dateien
    // bleiben eine Quelle. Bei Altbeständen den ganzen Eintrag vergleichen.
    q.rsplit_once(" · SHA256 ")
        .and_then(|(_, v)| v.split_whitespace().next())
        .filter(|s| pruefwert(s))
        .unwrap_or(q.trim())
        .to_lowercase()
}

fn unabhaengig(a: &Modell, b: &Modell) -> Result<(), String> {
    if a.id.trim().eq_ignore_ascii_case(b.id.trim())
        || !a.lauf.trim().is_empty() && a.lauf == b.lauf
    {
        return Err("Gleiche Projektkennung oder derselbe Lauf. Für Korrekturen ein unabhängig erstelltes Aufmaß öffnen.".into());
    }
    for m in [a, b] {
        let h = m.herkunft.to_lowercase();
        if h.contains("beispiel")
            || h.contains("synthetisch")
            || h.contains("testdaten")
            || h.contains("nur lesen")
        {
            return Err(
                "Beispiel-, Test- und schreibgeschützte Referenzdaten bleiben im Sichtvergleich."
                    .into(),
            );
        }
    }
    let links: BTreeSet<_> = a.quellen.iter().map(|s| original(s)).collect();
    if b.quellen
        .iter()
        .any(|q| !q.trim().is_empty() && links.contains(&original(q)))
    {
        return Err("Gemeinsames Original in beiden Quellenlisten. Andere Ausschnitte oder Zeitpunkte sind kein unabhängiger Beleg.".into());
    }
    let staende: BTreeSet<_> = a.messimporte.iter().map(|u| &u.stand).collect();
    let laeufe: BTreeSet<_> = a.messimporte.iter().map(|u| &u.lauf).collect();
    if b.messimporte
        .iter()
        .any(|v| staende.contains(&v.stand) || laeufe.contains(&v.lauf))
    {
        return Err(
            "Beide Modelle enthalten dasselbe räumliche Aufmaß. Die Vergleiche bleiben lesbar."
                .into(),
        );
    }
    if b.bezugspaare
        .iter()
        .any(|e| e.ruecknehmbar() && e.rechts.id == a.id)
    {
        return Err(
            "Das rechte Modell enthält Vorschläge aus diesem Entwurf. Rückübertragung gesperrt."
                .into(),
        );
    }
    Ok(())
}

pub(crate) struct Pruefung {
    pub eintrag: Bezugspaar,
    pub einpassung: Einpassung,
    pub vergleich: Abgleich,
    pub merkmale: Vec<Vec<Merkmal>>,
    pub sperre: Option<String>,
}

pub(crate) struct Merkmal {
    pub name: &'static str,
    pub werte: [Option<f64>; 2],
    pub delta: Option<f64>,
    pub konflikt: bool,
    pub belege: Option<[Status; 2]>,
    pub mass: Option<Mass>,
}

fn merkmale(
    a: &Modell,
    b: &Modell,
    index: &[Index<'_>; 2],
    p: &Paar,
    f: [f64; 2],
    grenze: f64,
) -> Vec<Merkmal> {
    let (l, r) = (&p.links, &p.rechts);
    let [u, v] = [&a.waende[l.wand], &b.waende[r.wand]];
    let belege = [0, 1]
        .map(|i| index[i].ergebnis(&Ziel::Oeffnung([u, v][i].id.clone(), [l, r][i].id.clone())));
    let mut aus = Vec::new();
    let mut zeile = |name: &'static str, x: Option<f64>, y: Option<f64>, mass: Option<Mass>| {
        let delta = y.zip(x).map(|(r, l)| r - l);
        let belege = mass.map(|m| {
            [0, 1].map(|i| {
                belege[i]
                    .as_ref()
                    .map_or(Status::Unbelegt, |b| b.status[m.spalte()])
            })
        });
        let konflikt = delta.is_some_and(|d| d.abs() > grenze)
            || belege.is_some_and(|b| {
                b.iter()
                    .any(|v| matches!(v, Status::Konflikt | Status::Veraendert))
            });
        aus.push(Merkmal {
            name,
            werte: [x, y],
            delta,
            konflikt,
            belege,
            mass,
        });
    };
    zeile("Breite", Some(l.breite), Some(r.breite), Some(Mass::Breite));
    zeile("Höhe", l.hoehe, r.hoehe, Some(Mass::Hoehe));
    zeile(
        "Brüstung ab Fuß",
        l.bruestung,
        r.bruestung,
        Some(Mass::Bruestung),
    );
    zeile(
        "Unterkante",
        l.lokale_unterkante_m,
        r.lokale_unterkante_m,
        None,
    );
    zeile("Sturz", l.lokaler_sturz_m, r.lokaler_sturz_m, None);
    zeile("Wandfuß", l.lokaler_fuss_m, r.lokaler_fuss_m, None);
    zeile(
        "Wandhöhe",
        a.wandhoehe(u).map(|v| v * f[0]),
        b.wandhoehe(v).map(|v| v * f[1]),
        None,
    );
    zeile(
        "Wanddicke",
        u.dicke.map(|d| d * f[0]),
        v.dicke.map(|d| d * f[1]),
        None,
    );
    zeile("Mitte X", Some(l.mitte[0]), Some(r.mitte[0]), None);
    zeile("Mitte Y", Some(l.mitte[1]), Some(r.mitte[1]), None);
    aus
}

pub(crate) fn berechnen(a: &Modell, b: &Modell, eingabe: Eingabe) -> Result<Pruefung, String> {
    a.pruefen()?;
    b.pruefen()?;
    let fit = eingabe.rechnen([&a.einheit, &b.einheit])?;
    let liste_fuer = |m: &Modell, i: usize| {
        let k = m
            .ebenen
            .iter()
            .position(|e| e.name == eingabe.geschosse[i])
            .ok_or("Das gewählte Geschoss fehlt im aktuellen Stand. Bitte erneut zuordnen.")?;
        Ok::<_, String>(liste(
            m,
            k,
            |p| fit.xy(i, p),
            fit.faktoren[i],
            if i == 0 { 0. } else { fit.versatz[2] },
        ))
    };
    let vergleich = zuordnen(
        eingabe.geschosse.clone(),
        liste_fuer(a, 0)?,
        liste_fuer(b, 1)?,
        eingabe.radius_m,
    )?;
    let sperre = if !fit.eingehalten(eingabe.grenze_m) {
        Some("Mindestens ein Pass- oder Kontrollpunkt überschreitet die Prüfgrenze. Nur Diagnose möglich.".into())
    } else if a.einheit != "m" {
        Some(
            "Links ist das Modell relativ. Vor einer Maßänderung den Entwurf separat kalibrieren."
                .into(),
        )
    } else {
        unabhaengig(a, b).err()
    };
    let eintrag = Bezugspaar {
        links: Stand::neu(a)?,
        rechts: Stand::neu(b)?,
        eingabe,
        korrektur: None,
        zurueckgenommen_in: None,
    };
    let index = [Index::neu(a), Index::neu(b)];
    let merkmale = vergleich
        .paare
        .iter()
        .map(|p| merkmale(a, b, &index, p, fit.faktoren, eintrag.eingabe.grenze_m))
        .collect();
    Ok(Pruefung {
        eintrag,
        einpassung: fit,
        vergleich,
        merkmale,
        sperre,
    })
}

pub(crate) struct Aenderung {
    pub text: String,
    links: String,
    rechts: String,
    entwurf: Modell,
}

impl Aenderung {
    fn neu(a: &Modell, b: &Modell, entwurf: Modell, text: String) -> Result<Self, String> {
        entwurf.pruefen()?;
        entwurf.schutz_oben(a)?;
        Ok(Self {
            text,
            links: hash(a)?,
            rechts: hash(b)?,
            entwurf,
        })
    }

    pub fn uebernehmen(self, a: &mut Modell, b: &Modell) -> Result<(), String> {
        if self.links != hash(a)? || self.rechts != hash(b)? {
            return Err(
                "Seit der Vorschau wurde ein Modell geändert. Vergleich erneut prüfen.".into(),
            );
        }
        self.entwurf.pruefen()?;
        *a = self.entwurf;
        Ok(())
    }
}

fn schutz(m: &Modell, w: &Wand, o: &Oeffnung, mass: Mass) -> Result<(), String> {
    if w.fixiert
        || m.fensterbuch
            .iter()
            .any(|e| e.enthaelt(&o.id) && e.befund == "Aufmaß")
    {
        return Err(format!(
            "{} · Die Wand ist fixiert oder für das Fenster liegt bereits ein Aufmaß vor.",
            o.id
        ));
    }
    if o.art != "Fenster" || !o.weiter_in.is_empty() || o.anschlag.is_some() || o.plan_als_tuer {
        return Err("Nur einzelne Fenster ohne geschossübergreifende Fortsetzung ändern.".into());
    }
    let ziel = Ziel::Oeffnung(w.id.clone(), o.id.clone());
    if m.messbuch.reihen.iter().any(|r| {
        r.ziel == ziel
            && matches!(
                r.beleg.methode,
                Methode::Feld | Methode::Instrument | Methode::Scan
            )
            && r.werte
                .get(mass.spalte())
                .is_some_and(|v| v.messung.is_some())
    }) {
        return Err(format!(
            "{} · Für {} liegt eine Messung vor. Die Korrektur im Messbuch prüfen.",
            o.id,
            mass.name()
        ));
    }
    if mass == Mass::Breite
        && m.fenstergruppen()
            .iter()
            .any(|g| g.felder.contains(&o.id.as_str()))
    {
        return Err("Die Breite gehört zu einer geteilten Öffnung. Gemeinsame Laibungen unter Brüstung und Teilung prüfen.".into());
    }
    Ok(())
}

impl Pruefung {
    fn stand_pruefen(&self, a: &Modell, b: &Modell) -> Result<(), String> {
        if !self.eintrag.aktuell(a, b) {
            return Err(
                "Modell oder Belege haben sich geändert. Die Punkte an beiden Ständen neu prüfen."
                    .into(),
            );
        }
        Ok(())
    }

    pub fn merken(&self, a: &Modell, b: &Modell) -> Result<Aenderung, String> {
        self.stand_pruefen(a, b)?;
        if a.bezugspaare.contains(&self.eintrag) {
            return Err("Dieser Bezug ist im linken Entwurf bereits gespeichert.".into());
        }
        let mut m = a.clone();
        m.bezugspaare.push(self.eintrag.clone());
        let status = if self.einpassung.eingehalten(self.eintrag.eingabe.grenze_m) {
            "Alle Punktabweichungen innerhalb der angegebenen Grenze."
        } else {
            "Prüfgrenze überschritten. Der Bezug bleibt offen."
        };
        Aenderung::neu(a,b,m,format!("{}\n{status} Nur die Zuordnung im linken Entwurf ablegen. Die Geometrie bleibt unverändert.",self.eintrag.beschreibung()))
    }

    /// Für die Anzeige vor der Belegeingabe und erneut vor dem Vorschlag.
    pub fn mass_pruefen(
        &self,
        a: &Modell,
        b: &Modell,
        paar: usize,
        mass: Mass,
    ) -> Result<(), String> {
        if let Some(s) = &self.sperre {
            return Err(s.clone());
        }
        let p = self
            .vergleich
            .paare
            .get(paar)
            .ok_or("Ein eindeutiges Fensterpaar auswählen.")?;
        let fehlt = "Fensterzuordnung verändert. Die Punkte erneut prüfen.";
        let w = a.waende.get(p.links.wand).ok_or(fehlt)?;
        let o = w
            .oeffnungen
            .get(p.links.index)
            .filter(|o| o.id == p.links.id)
            .ok_or(fehlt)?;
        let q = b
            .waende
            .get(p.rechts.wand)
            .and_then(|w| w.oeffnungen.get(p.rechts.index))
            .filter(|q| q.id == p.rechts.id)
            .ok_or(fehlt)?;
        schutz(a, w, o, mass)?;
        if q.art != "Fenster" || !q.weiter_in.is_empty() {
            return Err(
                "Rechts fehlt ein eindeutig als Fenster erfasstes Gegenstück ohne Fortsetzung."
                    .into(),
            );
        }
        if b.fensterpruefung(&q.id)
            .is_some_and(|e| e.befund == "offen" || e.feld_veraendert(b, &q.id))
        {
            return Err("Der rechte Fensterbefund ist offen oder seit der Prüfung verändert. Zuerst dort klären.".into());
        }
        if b.bezugspaare.iter().any(|e| {
            e.ruecknehmbar()
                && e.korrektur
                    .as_ref()
                    .is_some_and(|k| k.fenster == q.id && k.mass == mass)
        }) {
            return Err("Das rechte Maß ist selbst ein Modellvorschlag. Einen unabhängigen Originalbeleg wählen.".into());
        }
        let (z, u) = p
            .links
            .lokaler_fuss_m
            .zip(p.rechts.lokaler_fuss_m)
            .ok_or("Die Kote mindestens eines Wandfußes fehlt.")?;
        let grenze = self.eintrag.eingabe.grenze_m;
        if (z - u).abs() > grenze {
            return Err("Die Wandfüße weichen zu stark ab. Geschoss und Staffel prüfen.".into());
        }
        // Eine andere Breite verschiebt die Mitte. Nur gleichseitige
        // Laibungen dürfen ein Fensterpaar zusätzlich belegen.
        let marken = |v: &super::Objekt| {
            [-0.5, 0.5].map(|t| [0, 1].map(|i| v.mitte[i] + v.richtung[i] * v.breite * t))
        };
        let mut rechts = marken(&p.rechts);
        let (linksachse, rechtsachse) = (p.links.richtung, p.rechts.richtung);
        if linksachse[0] * rechtsachse[0] + linksachse[1] * rechtsachse[1] < 0. {
            rechts.swap(0, 1);
        }
        let rand = marken(&p.links)
            .into_iter()
            .zip(rechts)
            .map(|(x, y)| super::dist(x, y))
            .fold(f64::INFINITY, f64::min);
        if p.horizontal_m.min(rand) > grenze {
            return Err("Weder Mitte noch Laibung stimmen innerhalb der Prüfgrenze überein. Lage und Fensterzuordnung kontrollieren.".into());
        }
        let wert = mass
            .ziel(p)
            .ok_or("Dieses Maß fehlt rechts. Es wird kein Ersatzwert eingesetzt.")?;
        if mass.lesen(o).is_some_and(|v| (v - wert).abs() <= 1e-8) {
            return Err("Das gewählte Maß ist bereits gleich.".into());
        }
        if self.merkmale[paar]
            .iter()
            .find(|m| m.mass == Some(mass))
            .and_then(|m| m.belege)
            .is_some_and(|s| matches!(s[1], Status::Konflikt | Status::Veraendert))
        {
            return Err("Das rechte Maß widerspricht seinem Messbeleg oder wurde verändert. Zuerst den Quellstand prüfen.".into());
        }
        let mut probe = o.clone();
        mass.setzen(&mut probe, Some(wert))?;
        grenzen(a, w, &probe)
    }

    pub fn vorschlag(
        &self,
        a: &Modell,
        b: &Modell,
        paar: usize,
        mass: Mass,
        beleg: &str,
        bestaetigt: bool,
    ) -> Result<Aenderung, String> {
        self.stand_pruefen(a, b)?;
        unabhaengig(a, b)?;
        self.mass_pruefen(a, b, paar, mass)?;
        let p = &self.vergleich.paare[paar];
        let (w, r) = (&a.waende[p.links.wand], &b.waende[p.rechts.wand]);
        let (o, q) = (&w.oeffnungen[p.links.index], &r.oeffnungen[p.rechts.index]);
        if !bestaetigt || !belegt(beleg) {
            return Err("Dasselbe Fenster und die unabhängige Herkunft bestätigen. Den Beleg für genau dieses Maß eintragen.".into());
        }
        let fundstelle = original(beleg);
        if a.quellen.iter().any(|q| original(q) == fundstelle)
            || a.messbuch.reihen.iter().any(|s| {
                original(&s.beleg.quelle) == fundstelle
                    || original(&s.beleg.kontrolle) == fundstelle
            })
        {
            return Err("Die angegebene Fundstelle wird im linken Entwurf bereits verwendet. Einen unabhängigen Beleg wählen.".into());
        }
        let mut quelle = q.quelle.trim().to_owned();
        if let Some(serie) = Index::neu(b).ergebnis(&Ziel::Oeffnung(r.id.clone(), q.id.clone())) {
            let status = serie.status[mass.spalte()];
            if let Some(reihe) = serie
                .reihe
                .filter(|reihe| reihe.werte[mass.spalte()].messung.is_some())
            {
                let id = original(&reihe.beleg.quelle);
                if a.messbuch
                    .reihen
                    .iter()
                    .any(|s| original(&s.beleg.quelle) == id || original(&s.beleg.kontrolle) == id)
                {
                    return Err("Der rechte Messbeleg wird links bereits verwendet.".into());
                }
                quelle = format!(
                    "{} · {} · {} · {}",
                    quelle,
                    reihe.beleg.methode.text(),
                    reihe.beleg.quelle,
                    status.text()
                );
            }
        }
        if let Some(e) = b.fensterpruefung(&q.id) {
            quelle = format!("{} · {} · {}", quelle, e.befund, e.beleg);
        }
        if quelle.is_empty() {
            quelle = format!("{} · {} · manueller Quellbeleg", b.name, q.id);
        }
        let (z, u) = p
            .links
            .lokaler_fuss_m
            .zip(p.rechts.lokaler_fuss_m)
            .ok_or("Die Kote mindestens eines Wandfußes fehlt.")?;
        let wert = mass
            .ziel(p)
            .ok_or("Dieses Maß fehlt rechts. Es wird kein Ersatzwert eingesetzt.")?;
        let alt = mass.lesen(o);
        let k = Korrektur {
            wand: w.id.clone(),
            fenster: o.id.clone(),
            anker: anker(a, w, o)?,
            quellwand: r.id.clone(),
            quellfenster: q.id.clone(),
            quelle,
            beleg: beleg.trim().into(),
            mass,
            vorher_m: alt,
            nachher_m: wert,
            quellwert: mass.lesen(q).ok_or("Das Quellmaß fehlt.")?,
            fuss_m: [z, u],
            abstand_m: p.horizontal_m,
        };
        let mut eintrag = self.eintrag.clone();
        let (vermerk, hinweis) = eintrag.vermerk(&k, a.bezugspaare.len());
        let mut m = a.clone();
        let ziel = &mut m.waende[p.links.wand].oeffnungen[p.links.index];
        mass.setzen(ziel, Some(wert))?;
        grenzen(a, w, ziel)?;
        ziel.quelle.insert_str(0, &vermerk);
        ziel.offen.push(hinweis);
        let folge = match mass {
            Mass::Breite => format!("Die erste Laibung bleibt bei {:.4} m. Die zweite liegt danach bei {:.4} m ab Wandanfang.",o.ab,o.ab+wert),
            Mass::Hoehe | Mass::Bruestung => format!("Sturz im linken Bezug danach {}.",meter(ziel.bruestung.zip(ziel.hoehe).map(|(h,v)| z+h+v))),
        };
        eintrag.korrektur = Some(k);
        let text = format!("{}\n{folge}\nRechts · {} · Revision {}\nNur dieses Maß im linken Entwurf ändern. Vorschlag am Bau prüfen.",
            eintrag.beschreibung(),eintrag.rechts.id,eintrag.rechts.revision);
        m.bezugspaare.push(eintrag);
        Aenderung::neu(a, b, m, text)
    }
}

fn grenzen(m: &Modell, w: &Wand, o: &Oeffnung) -> Result<(), String> {
    if o.ab + o.breite > w.laenge() + 1e-6 {
        return Err(
            "Bei festem Abstand ab Wandanfang reicht das Fenster über das Wandende hinaus.".into(),
        );
    }
    if let Some(max) = m.wandhoehe(w) {
        if o.hoehe.is_some_and(|h| h > max + 1e-6)
            || o.bruestung.is_some_and(|z| z >= max)
            || o.bruestung
                .zip(o.hoehe)
                .is_some_and(|(z, h)| z + h > max + 1e-6)
        {
            return Err("Das Fenster überschreitet den verfügbaren Wandabschluss.".into());
        }
    }
    Ok(())
}

pub(crate) fn ruecknahme(a: &Modell, b: &Modell, i: usize) -> Result<Aenderung, String> {
    let e = a
        .bezugspaare
        .get(i)
        .filter(|e| e.ruecknehmbar() && e.links.id == a.id)
        .ok_or("Keine aktive Korrektur dieses Entwurfs.")?;
    let k = e.korrektur.as_ref().ok_or("Kein Fenstermaß hinterlegt.")?;
    let (wi, w) = a
        .waende
        .iter()
        .enumerate()
        .find(|(_, w)| w.id == k.wand)
        .ok_or("Die ursprüngliche Wand fehlt.")?;
    let (oi, o) = w
        .oeffnungen
        .iter()
        .enumerate()
        .find(|(_, o)| o.id == k.fenster)
        .ok_or("Das ursprüngliche Fenster fehlt.")?;
    schutz(a, w, o, k.mass)?;
    if anker(a, w, o)? != k.anker
        || k.mass.lesen(o) != Some(k.nachher_m)
        || a.bezugspaare[i + 1..].iter().any(|j| {
            j.ruecknehmbar()
                && j.korrektur
                    .as_ref()
                    .is_some_and(|n| n.fenster == k.fenster && n.mass == k.mass)
        })
    {
        return Err("Wand, Lage oder dieses Maß wurden weiterbearbeitet. Die spätere Änderung bleibt geschützt.".into());
    }
    let (vermerk, hinweis) = e.vermerk(k, i);
    if o.quelle.matches(vermerk.as_str()).count() != 1
        || o.offen.iter().filter(|h| *h == &hinweis).count() != 1
    {
        return Err("Der damalige Quellvermerk hat sich geändert. Rücknahme gesperrt.".into());
    }
    let mut m = a.clone();
    let ziel = &mut m.waende[wi].oeffnungen[oi];
    k.mass.setzen(ziel, k.vorher_m)?;
    grenzen(a, w, ziel)?;
    ziel.quelle = ziel.quelle.replacen(&vermerk, "", 1);
    ziel.offen.retain(|v| v != &hinweis);
    m.bezugspaare[i].zurueckgenommen_in = Some(Stand::neu(&m)?.revision);
    Aenderung::neu(
        a,
        b,
        m,
        format!(
            "{} · Nur {} von {} auf {} zurücksetzen. Alle übrigen Maße bleiben erhalten.",
            k.fenster,
            k.mass.name(),
            meter(Some(k.nachher_m)),
            meter(k.vorher_m)
        ),
    )
}

/// Nur den gespeicherten Nachweis prüfen. Ein später umbenanntes Geschoss,
/// ein gelöschtes Fenster oder neue Medien machen den alten Stand historisch.
pub(crate) fn pruefen(m: &Modell) -> Result<(), String> {
    if m.bezugspaare.len() > 4096
        || m.bezugspaare
            .iter()
            .map(|b| b.eingabe.punkte.len())
            .sum::<usize>()
            > 65_536
    {
        return Err("Zu viele Modellvergleiche in diesem Entwurf.".into());
    }
    for e in &m.bezugspaare {
        if !e.links.gueltig()
            || !e.rechts.gueltig()
            || e.zurueckgenommen_in
                .as_ref()
                .is_some_and(|s| !pruefwert(s) || e.korrektur.is_none())
        {
            return Err("Kennungen und Revisionen des Modellvergleichs prüfen.".into());
        }
        let fit = e.eingabe.rechnen([&e.links.einheit, &e.rechts.einheit])?;
        if let Some(k) = &e.korrektur {
            let soll = k.quellwert * fit.faktoren[1]
                + if k.mass == Mass::Bruestung {
                    k.fuss_m[1] - k.fuss_m[0]
                } else {
                    0.
                };
            if !fit.eingehalten(e.eingabe.grenze_m)
                || e.links.einheit != "m"
                || e.links.id == e.rechts.id
                || !pruefwert(&k.anker)
                || !belegt(&k.beleg)
                || [
                    &k.wand,
                    &k.fenster,
                    &k.quellwand,
                    &k.quellfenster,
                    &k.quelle,
                ]
                .iter()
                .any(|s| s.trim().is_empty())
                || !k.mass.gueltig(k.vorher_m)
                || !k.mass.gueltig(Some(k.nachher_m))
                || !k.mass.gueltig(Some(k.quellwert))
                || !k.fuss_m.iter().all(|z| z.is_finite())
                || (k.fuss_m[0] - k.fuss_m[1]).abs() > e.eingabe.grenze_m
                || !(0.0..=e.eingabe.radius_m).contains(&k.abstand_m)
                || (soll - k.nachher_m).abs() > 1e-7
            {
                return Err(
                    "Die Entscheidung zum Fenstermaß passt nicht zum gespeicherten Nachweis."
                        .into(),
                );
            }
        }
    }
    Ok(())
}
