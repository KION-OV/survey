//! Eingaben am Zeiger gehören zum aktuellen Werkzeug, nie zum Messbuch.
//! Erst die Bestätigung legt im eigenen Entwurf ein Bauteil an.
use super::*;

#[derive(Default)]
pub(super) struct Eingabe {
    text: [String; 3],
    feld: usize,
    enter: bool,
    fehler: Option<String>,
}

#[derive(Clone, Copy)]
enum Vorschau {
    Punkt(Punkt, Option<f64>),
    Oeffnung { wand: usize, ab: f64, breite: f64 },
    Hoehe(f64),
}

fn masswert(text: &str) -> Result<f64, String> {
    let v = geometrie::eingabe(text, "m")?;
    if v.abs() >= 100000. {
        return Err("Maß außerhalb des Zeichenbereichs.".into());
    }
    Ok(v)
}
fn laenge(text: &str) -> Result<f64, String> {
    let d = masswert(text)?;
    if d < 0.0001 {
        return Err("Eine positive Länge eingeben.".into());
    }
    Ok(d)
}
fn winkel(text: &str) -> Result<f64, String> {
    let text = text.trim();
    text.strip_suffix('°')
        .unwrap_or(text)
        .trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && v.abs() <= 3600.)
        .ok_or_else(|| "Winkel in Grad eingeben.".into())
}
fn koordinaten(text: &str, a: Option<Punkt>) -> Result<Punkt, String> {
    let (null, paar) = match text.strip_prefix('=') {
        Some(s) => ([0., 0.], s),
        None => (a.unwrap_or([0., 0.]), text),
    };
    let (x, y) = paar
        .split_once(';')
        .ok_or("X und Y mit einem Strichpunkt trennen.")?;
    Ok([null[0] + masswert(x)?, null[1] + masswert(y)?])
}

impl Eingabe {
    pub(super) fn aktiv(&self) -> bool {
        self.feld != 0 || self.text.iter().any(|s| !s.is_empty()) || self.fehler.is_some()
    }
    fn ziel(
        &self,
        b: &Blatt,
        m: &Modell,
        p: Punkt,
        wand: Option<(usize, f64)>,
    ) -> Result<Vorschau, String> {
        let [erstes, zweites, hoehe] = self.text.each_ref().map(|s| s.trim());
        if matches!(b.werkzeug, Werkzeug::Fenster | Werkzeug::Tuer) {
            let breite = laenge(erstes)?;
            let (k, station) = wand.ok_or("Auf die Trägerwand zeigen.")?;
            let w = &m.waende[k];
            if w.fixiert {
                return Err(format!("{} ist fixiert.", w.id));
            }
            let mitte = if zweites.is_empty() {
                station
            } else {
                masswert(zweites)?
            };
            let ab = mitte - breite * 0.5;
            if ab < -1e-8 || ab + breite > w.laenge() + 1e-8 {
                return Err("Breite und Mitte passen nicht auf die Wand.".into());
            }
            return Ok(Vorschau::Oeffnung {
                wand: k,
                ab: ab.max(0.),
                breite,
            });
        }
        let h = (!hoehe.is_empty()).then(|| laenge(hoehe)).transpose()?;
        if erstes.is_empty() && zweites.is_empty() {
            if let Some(h) = h {
                return Ok(Vorschau::Hoehe(h));
            }
        }
        let z = if erstes.contains([';', '=']) {
            if !zweites.is_empty() {
                return Err("Entweder X und Y oder Länge und Winkel eingeben.".into());
            }
            koordinaten(erstes, b.anker)?
        } else {
            let a = b
                .anker
                .ok_or("Den Startpunkt wählen oder X und Y eingeben.")?;
            let (l, w) = match erstes.split_once('<') {
                Some((l, w)) if l.trim().is_empty() || w.trim().is_empty() => {
                    return Err("Länge und Winkel vollständig eingeben.".into())
                }
                Some((l, w)) if zweites.is_empty() => (l, w),
                Some(_) => return Err("Den Winkel nur einmal eingeben.".into()),
                None => (erstes, zweites),
            };
            let richtung = if !w.trim().is_empty() {
                let (s, c) = winkel(w)?.to_radians().sin_cos();
                [c, s]
            } else {
                let d = dist(a, p);
                if d < 1e-8 {
                    return Err("Richtung zeigen oder Winkel angeben.".into());
                }
                [(p[0] - a[0]) / d, (p[1] - a[1]) / d]
            };
            let d = if l.trim().is_empty() {
                (p[0] - a[0]) * richtung[0] + (p[1] - a[1]) * richtung[1]
            } else {
                laenge(l)?
            };
            if d < 0.0001 {
                return Err("Auf das Ende der Wand zeigen oder die Länge eingeben.".into());
            }
            [a[0] + richtung[0] * d, a[1] + richtung[1] * d]
        };
        if z.iter().any(|x| !x.is_finite() || x.abs() >= 100000.)
            || b.anker.is_some_and(|a| dist(a, z) < 0.0001)
        {
            return Err("Punkt oder Wandlänge prüfen.".into());
        }
        Ok(Vorschau::Punkt(z, h))
    }
}

impl Blatt {
    pub(crate) fn mass_offen(&self) -> bool {
        self.sicht == Sicht::Grundriss
            && matches!(
                self.werkzeug,
                Werkzeug::Wand | Werkzeug::Fenster | Werkzeug::Tuer
            )
            && self.direkt.text.iter().any(|s| !s.trim().is_empty())
    }

    pub(crate) fn eingabe_verwerfen(&mut self) -> bool {
        let aktiv = self.direkt.aktiv();
        self.direkt = Eingabe::default();
        aktiv
    }

    #[cfg(test)]
    pub(crate) fn zeichentest(&self) -> (&[String; 3], usize, Option<&str>) {
        (
            &self.direkt.text,
            self.direkt.feld,
            self.direkt.fehler.as_deref(),
        )
    }

    pub(crate) fn eingabe_beginnen(&mut self) {
        self.direkt.enter = false;
        if !matches!(
            self.werkzeug,
            Werkzeug::Wand | Werkzeug::Fenster | Werkzeug::Tuer
        ) {
            self.eingabe_verwerfen();
        }
    }

    /// Die Werkzeugkürzel bleiben erhalten. Nur auf eine Zahl folgendes M
    /// steht für Meter. Ein Textfeld oder Dialog erhält immer Vorrang.
    pub(crate) fn mass_tasten(&mut self, c: &Context) -> bool {
        if self.sicht != Sicht::Grundriss
            || self.fenster.is_some()
            || !matches!(
                self.werkzeug,
                Werkzeug::Wand | Werkzeug::Fenster | Werkzeug::Tuer
            )
            || c.memory(|m| m.any_popup_open())
            || !c.input(|i| {
                i.pointer
                    .hover_pos()
                    .is_some_and(|p| self.zeichenfeld.contains(p))
            })
        {
            return false;
        }
        let e = &mut self.direkt;
        let wand = self.werkzeug == Werkzeug::Wand;
        let anzahl = if wand { 3 } else { 2 };
        let mut benutzt = false;
        c.input_mut(|i| {
            let command = i.modifiers.command;
            i.events.retain(|evt| {
                let raw = match evt {
                    Event::Text(s) if !command => Some(s.as_str()),
                    Event::Paste(s) => Some(s.trim()),
                    _ => None,
                };
                if let Some(raw) = raw {
                    if raw.is_empty()
                        || !e.aktiv()
                            && !raw
                                .chars()
                                .any(|c| c.is_ascii_digit() || "=+-.,;".contains(c))
                    {
                        return true;
                    }
                    let feld = &mut e.text[e.feld];
                    if feld.len() + raw.len() > 64 {
                        *feld = "…".into();
                        e.fehler = Some("Zu lange Eingabe. Das Feld erneut ausfüllen.".into());
                    } else {
                        feld.push_str(raw);
                        e.fehler = None;
                    }
                    benutzt = true;
                    return false;
                }
                let Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = evt
                else {
                    return true;
                };
                if modifiers.command || modifiers.alt {
                    return true;
                }
                match key {
                    Key::Tab => {
                        e.feld = if wand && self.anker.is_none() {
                            if e.feld == 0 {
                                2
                            } else {
                                0
                            }
                        } else if modifiers.shift {
                            (e.feld + anzahl - 1) % anzahl
                        } else {
                            (e.feld + 1) % anzahl
                        };
                    }
                    Key::Backspace if e.aktiv() => {
                        if e.text[e.feld].pop().is_none() {
                            e.feld = e.feld.saturating_sub(1);
                        }
                    }
                    Key::Delete if e.aktiv() => e.text[e.feld].clear(),
                    Key::Enter if e.aktiv() => e.enter = true,
                    Key::M if e.aktiv() => return false,
                    _ => return true,
                }
                e.fehler = None;
                benutzt = true;
                false
            });
        });
        benutzt
    }

    fn festlegen(&mut self, m: &mut Modell, ziel: Vorschau) -> Result<(), String> {
        let mut neu = m.clone();
        let vorher = (
            self.wand,
            self.loch,
            self.anker,
            self.hoehe,
            self.eigenschaften,
            self.bestand,
            self.detail,
        );
        match ziel {
            Vorschau::Punkt(p, h) => {
                if let Some(h) = h {
                    self.hoehe = Some(h)
                }
                self.klick(&mut neu, p, None);
            }
            Vorschau::Hoehe(h) => self.hoehe = Some(h),
            Vorschau::Oeffnung { wand, ab, breite } => {
                let id = neu.id_frei(if self.werkzeug == Werkzeug::Tuer {
                    "T"
                } else {
                    "F"
                });
                let w = &mut neu.waende[wand];
                self.wahl(Some(wand), Some(w.oeffnungen.len()));
                w.oeffnungen.push(Oeffnung {
                    id,
                    art: self.werkzeug.name().into(),
                    ab,
                    breite,
                    quelle: "Manuell gezeichnet · Breite und Mitte".into(),
                    ..Default::default()
                });
                self.eigenschaften = true;
            }
        }
        if neu != *m {
            if let Err(e) = neu
                .pruefen()
                .and_then(|_| neu.schutz_oben(m))
                .and_then(|_| massfolgen(m, &neu))
            {
                (
                    self.wand,
                    self.loch,
                    self.anker,
                    self.hoehe,
                    self.eigenschaften,
                    self.bestand,
                    self.detail,
                ) = vorher;
                return Err(e);
            }
            *m = neu;
        }
        self.meldung.clear();
        Ok(())
    }

    pub(super) fn zeicheneingabe(
        &mut self,
        p: &Painter,
        m: &mut Modell,
        maus: Pos2,
        punkt: Punkt,
        wand: Option<(usize, f64)>,
        at: impl Fn(Punkt) -> Pos2,
        klick: bool,
    ) -> bool {
        if !self.direkt.aktiv() {
            return false;
        }
        let ziel = self.direkt.ziel(self, m, punkt, wand);
        let bestaetigen = std::mem::take(&mut self.direkt.enter) || klick;
        if bestaetigen {
            match ziel.clone().and_then(|z| self.festlegen(m, z)) {
                Ok(()) => {
                    self.eingabe_verwerfen();
                    p.ctx().request_repaint();
                    return true;
                }
                Err(fehler) => self.direkt.fehler = Some(fehler),
            }
        }
        let marke = |pt| p.circle(pt, 4., WHITE, (2., TEAL));
        match ziel.as_ref() {
            Ok(Vorschau::Punkt(z, _)) => {
                if let Some(a) = self.anker {
                    strecke(p, at(a), at(*z), TEAL, 2.);
                }
                marke(at(*z));
                self.maus = Some(*z);
            }
            Ok(&Vorschau::Oeffnung { wand, ab, breite }) => {
                let w = &m.waende[wand];
                let (a, b) = (at(w.punkt(ab)), at(w.punkt(ab + breite)));
                strecke(p, a, b, TEAL, 5.);
                marke(a);
                marke(b);
            }
            _ => (),
        }
        let fehler = self.direkt.fehler.as_ref().or(ziel.as_ref().err());
        self.felder(p, maus, punkt, m, wand, fehler);
        true
    }

    fn felder(
        &self,
        p: &Painter,
        q: Pos2,
        punkt: Punkt,
        m: &Modell,
        wand: Option<(usize, f64)>,
        fehler: Option<&String>,
    ) {
        let met = |v: f64| format!("{} m", crate::anzeige::zahl(v, 3));
        let e = &self.direkt;
        let mut zeilen = Vec::new();
        if self.werkzeug == Werkzeug::Wand {
            if let Some(a) = self.anker {
                let polar = e.text[0].contains([';', '<', '=']);
                zeilen.push((
                    0,
                    if polar { "Punkt" } else { "Länge" },
                    met(dist(a, punkt)),
                ));
                let grad = (punkt[1] - a[1]).atan2(punkt[0] - a[0]).to_degrees();
                if !polar || e.feld == 1 || !e.text[1].is_empty() {
                    zeilen.push((
                        1,
                        "Winkel",
                        if polar {
                            "–".into()
                        } else {
                            format!("{}°", crate::anzeige::zahl(grad, 1))
                        },
                    ));
                }
            } else {
                zeilen.push((0, "Start X und Y", "anklicken".into()));
            }
            zeilen.push((2, "Höhe", self.hoehe.map_or("offen".into(), met)));
        } else {
            zeilen.push((0, "Breite", "offen".into()));
            zeilen.push((
                1,
                "Mitte ab A",
                wand.map_or("Wand wählen".into(), |(_, s)| met(s)),
            ));
        }
        let r = p.clip_rect().shrink(5.);
        let w = 245_f32.min(r.width());
        if w < 130. || r.height() < 65. {
            return;
        }
        let zusatz = if let Some(t) = fehler {
            t.clone()
        } else if let Some((k, _)) = wand.filter(|_| self.werkzeug != Werkzeug::Wand) {
            format!("{} · Tab wechseln · Eingabe setzen", m.waende[k].id)
        } else {
            "Tab wechseln · Eingabe setzen".to_owned()
        };
        let hilfe = p.layout(
            zusatz,
            sem(11.5),
            if fehler.is_some() { RED } else { SUB },
            w - 16.,
        );
        let h = zeilen.len() as f32 * 25. + hilfe.size().y + 16.;
        let x = if q.x + 18. + w <= r.right() {
            q.x + 18.
        } else {
            q.x - 18. - w
        };
        let y = if q.y - 18. - h >= r.top() {
            q.y - h - 18.
        } else {
            q.y + 18.
        };
        let ort = pos2(
            x.clamp(r.left(), (r.right() - w).max(r.left())),
            y.clamp(r.top(), (r.bottom() - h).max(r.top())),
        );
        let panel = Rect::from_min_size(ort, vec2(w, h));
        p.rect(panel, 7, WHITE, (1., EDGE), StrokeKind::Inside);
        for (reihe, (ix, name, live)) in zeilen.into_iter().enumerate() {
            let am = ort + vec2(8., 16. + 25. * reihe as f32);
            let aktiv = e.feld == ix;
            let eingabe = &e.text[ix];
            let wert = if eingabe.is_empty() { &live } else { eingabe };
            let feld = Rect::from_min_max(
                am + vec2((w * 0.39).min(88.), -11.),
                am + vec2(w - 16., 11.),
            );
            if aktiv {
                p.rect(feld, 4, SOFT, (1., TEAL), StrokeKind::Inside);
            }
            p.with_clip_rect(Rect::from_min_max(am - vec2(0., 11.), feld.left_bottom()))
                .text(
                    am,
                    Align2::LEFT_CENTER,
                    name,
                    sem(11.5),
                    if aktiv { TEAL } else { SUB },
                );
            p.with_clip_rect(feld.shrink(2.)).text(
                feld.right_center() - vec2(5., 0.),
                Align2::RIGHT_CENTER,
                wert,
                sem(12.5),
                if eingabe.is_empty() { SUB } else { INK },
            );
        }
        p.galley(
            panel.left_bottom() + vec2(8., -hilfe.size().y - 7.),
            hilfe,
            SUB,
        );
    }
}
