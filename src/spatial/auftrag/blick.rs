//! Seitlicher Vorschlag bei möglicher Verdeckung. Nur für die nächste
//! Aufnahme. Quelle, Wandachse, Prüfwerte und Ortsbezug bleiben erhalten.
use super::*;
use crate::sprache::{satz, t};

#[derive(Clone, Copy)]
pub(in crate::spatial) struct Blick {
    gruppe: u64,
    punkte: u64,
    winkel: [f64; 2],
    von_links: bool,
}

impl Blick {
    pub(in crate::spatial) fn aus(befund: &Value) -> Option<Self> {
        let gruende = befund["issues"].as_array()?;
        if !gruende.iter().any(|g| g == "foreground")
            || gruende.iter().any(|g| {
                matches!(
                    g.as_str(),
                    Some("ambiguous" | "planeConflict" | "noCommonRim" | "imageConflict")
                )
            })
        {
            return None;
        }
        let mut gruppen = befund["images"]
            .as_array()?
            .iter()
            .filter(|bild| bild["sight"]["foreground"].get("lower").is_some());
        // Verschiedene Bildverbände dürfen sich nicht gegenseitig bestätigen.
        let bild = gruppen.next()?;
        if gruppen.next().is_some() {
            return None;
        }
        let gruppe = bild["group"].as_u64()?.checked_add(1)?;
        let vorne = &bild["sight"]["foreground"];
        let rand = &vorne["lower"];
        let punkte = rand["points"].as_u64()?;
        let [a, b] = rand["views"].as_array()?.as_slice() else {
            return None;
        };
        let [p, q, r] = serde_json::from_value::<[u64; 3]>(rand["indices"].clone()).ok()?;
        if p >= q
            || q >= r
            || punkte < 3
            || punkte > vorne["points"].as_u64()?
            || !(6..=65536).contains(&rand["rays"].as_u64()?)
            || punkte > rand["rays"].as_u64()? / 2
            || a["view"] == b["view"]
            || [a, b].iter().any(|v| {
                v["view"].as_str().is_none_or(str::is_empty)
                    || v["observations"].as_u64() != Some(punkte)
            })
        {
            return None;
        }
        let (lo, hi) = (a["angleDeg"].as_f64()?, b["angleDeg"].as_f64()?);
        if hi - lo < 3. || lo < -75. || hi > 75. {
            return None;
        }
        if lo < 5. && hi > -5. {
            return None;
        }
        Some(Self {
            gruppe,
            punkte,
            winkel: [lo, hi],
            von_links: hi <= -5.,
        })
    }
    pub(in crate::spatial) fn grund(self) -> String {
        let Self {
            gruppe,
            punkte,
            winkel: [a, b],
            von_links,
        } = self;
        let ort = t(if von_links { "von links" } else { "von rechts" });
        let (u, v) = (a.abs().min(b.abs()), a.abs().max(b.abs()));
        satz!("Gruppe {gruppe} · Zwei Aufnahmen {ort} ({u:.1}° und {v:.1}°) zeigen {punkte} gemeinsame Punkte vor dem unteren Drittel der Öffnung. Die Unterkante könnte verdeckt sein.")
    }
    pub(in crate::spatial) fn schritt(self) -> &'static str {
        t(if self.von_links {
            "Zugang prüfen und die Unterkante möglichst von rechts mit dem Fertigfußboden aufnehmen."
        } else {
            "Zugang prüfen und die Unterkante möglichst von links mit dem Fertigfußboden aufnehmen."
        })
    }
}

impl Item {
    /// Nur die bewusste Entscheidung für genau diesen Sichtbefund zählt.
    /// Die Nähe zu einem anderen Fenster genügt auch bei gleichem Maß nicht.
    pub(in crate::spatial) fn sicht(&self, n: usize, lauf: Option<&Run>) -> Option<Blick> {
        let lauf = lauf.filter(|r| r.consent && r.field.is_none())?;
        let h = self.holes.get(n)?;
        if self.kind != "Wand"
            || h.kind != "Fenster"
            || self.proof.reversed
            || self.geom[..6] != self.source.geom[..6]
            || self.old_base.is_some()
            || self.correcting
            || !self.pending.is_empty()
            || !self.supplements.is_empty()
            || h.sill
                .as_ref()
                .is_some_and(|p| p.value.mm.is_some() || p.control.mm.is_some())
        {
            return None;
        }
        let mut treffer = self
            .proof
            .decisions
            .iter()
            .filter(|d| d["opening"] == true)
            .map(|d| &d["observation"])
            .filter(|obs| {
                obs.get("run").is_none() && h.id == format!("{}/R{}", self.id, &sha(obs)[..12])
            });
        let obs = treffer.next()?;
        if treffer.next().is_some() || !self.source.quality["unresolved"].as_array()?.contains(obs)
        {
            return None;
        }
        let [x, z, ..] = serde_json::from_value::<[f64; 4]>(obs["rect"].clone()).ok()?;
        if h.rect[..2] != [x, z] {
            return None;
        }
        let blick = Blick::aus(obs)?;
        let k = usize::try_from(blick.gruppe - 1).ok()?;
        let bild = obs["images"].as_array()?.iter().find(|b| b["group"] == k)?;
        bildpunkt::blickpaar(
            lauf.groups.get(k)?,
            &lauf.files,
            &bild["sight"]["foreground"]["lower"],
        )?;
        Some(blick)
    }
}
impl Auftrag {
    pub(super) fn mit_befund(self, wand: &Item, n: usize, lauf: Option<&Run>) -> Self {
        if let Some(blick) = wand.sicht(n, lauf) {
            Self {
                hinweis: Some((blick, wand.run.clone())),
                ..self.mit_standpunkt(Some(if blick.von_links {
                    Standpunkt::Rechts
                } else {
                    Standpunkt::Links
                }))
            }
        } else {
            self
        }
    }
    pub(in crate::spatial) fn hinweis(&self) -> Option<String> {
        self.hinweis
            .as_ref()
            .map(|(b, _)| format!("{} {}", b.grund(), b.schritt()))
    }
}

impl Survey {
    pub(in crate::spatial) fn planblick(&self, job: Auftrag, p: &Plan, id: &str) -> Auftrag {
        if let Some((i, n)) = self.nachmessziel(p, id) {
            let wand = &self.items[i];
            job.mit_befund(wand, n, self.runs.get(&wand.run))
        } else {
            job
        }
    }
}
