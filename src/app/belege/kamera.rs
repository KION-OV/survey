use super::*;
pub(in crate::app) mod vergleich;
use crate::atelier::kamerabild::{self, Bild};

#[derive(Default)]
pub(super) struct Anzeige {
    pub netz: bool,
    pub punkte: bool,
    vorher: bool,
    gross: bool,
}
impl Anzeige {
    pub fn gross(&self) -> bool {
        self.netz && self.gross
    }
    pub fn leiste(
        &mut self,
        ui: &mut Ui,
        m: &Modell,
        idx: usize,
        messen: &mut bool,
        durchlicht: &mut bool,
    ) {
        let Some((s, q)) = m.kamerabild(idx) else {
            return;
        };
        let alt = !s.aktuell(m);
        ui.horizontal_wrapped(|ui|{
            if !q.linien.is_empty() && ui.toggle_value(&mut self.netz,crate::sprache::t("Modellkanten")).clicked(){
                *messen=false;
                *durchlicht=false;
            }
            if self.netz{
                if !q.vorher.is_empty(){ui.toggle_value(&mut self.vorher,crate::sprache::t("Vorher"));}
                ui.toggle_value(&mut self.gross,crate::sprache::t("Volles Bild"));
            }
            ui.toggle_value(&mut self.punkte,crate::sprache::t("Bildmarken"));
            ui.menu_button(q.titel(),|ui|{
                ui.set_max_width(320.);
                ui.label(crate::ki::anzeigen(&q.befund));
                if let Some(p)=&q.projektion{
                    if let Some([x,y,z])=p.standort{
                        ui.label(crate::sprache::satz!("Standort X {x:.2} · Y {y:.2} · Z {z:.2} {}",m.einheit));
                    }
                    if let Some(f)=p.brennweite_px{ui.label(crate::sprache::satz!("Brennweite {f:.1} px"));}
                    ui.label(txt(&p.optik));
                    ui.label(txt(crate::sprache::satz!("{} Passpunkte · {} Kontrollpunkte · {} × {} px",p.passpunkte,p.kontrollen,q.pixel[0],q.pixel[1])));
                }
                hoehe(ui,q);
                versatz(ui,q);
                zielblicke(ui,s,Some(q.bild),&m.einheit);
                spuren(ui,s,q.bild);
                ui.label(txt("Wände türkis, Öffnungen pink. Kreuze zeigen die beobachteten Ecken. Grün dient der Kontrolle, Gelb zeigt den Prüfbereich."));
                ui.label(txt("Eine Bildkontrolle ersetzt keine Messung am Bau.").color(WARNUNG));
            });
            if alt {ui.label(txt("Archivstand · Modell geändert, neu abgleichen.").color(WARNUNG));}
        });
    }
    pub fn malen(
        &self,
        p: &Painter,
        bild: &Bild,
        m: &Modell,
        b: &mut Blatt,
        at: &impl Fn(Punkt) -> Pos2,
        click: Option<Pos2>,
    ) {
        let wahl = b.objekt(m).map(|w| {
            b.loch
                .and_then(|k| w.oeffnungen.get(k))
                .map_or(&w.id, |o| &o.id)
        });
        let mut treffer = None;
        let mut mindest = 7.;
        if self.netz {
            let ids = m
                .waende
                .iter()
                .map(|w| w.id.as_str())
                .collect::<std::collections::BTreeSet<_>>();
            let linien = if self.vorher && !bild.vorher.is_empty() {
                &bild.vorher
            } else {
                &bild.linien
            };
            for l in linien {
                let [x, y, u, v] = l.1.map(|n| n as f64 / 10000.);
                let (a, z) = (at([x, y]), at([u, v]));
                let wand = ids.contains(l.0.as_str());
                let (farbe, breite) = if wahl == Some(&l.0) {
                    (Color32::YELLOW, 2.4)
                } else if wand {
                    (Color32::from_rgb(0, 200, 215), 1.1)
                } else {
                    (Color32::from_rgb(255, 57, 125), 1.6)
                };
                p.line_segment([a, z], (breite, farbe));
                if let Some(pt) = click {
                    let t = ((pt - a).dot(z - a) / (z - a).length_sq().max(0.001)).clamp(0., 1.);
                    let d = pt.distance(a + (z - a) * t) + if wand { 1. } else { 0. };
                    if d < mindest {
                        mindest = d;
                        treffer = Some(l.0.as_str());
                    }
                }
            }
        }
        if self.punkte {
            for q in &bild.marken {
                let o = at(q.uv);
                let farbe = match q.rolle.as_str() {
                    "Ziel" => Color32::YELLOW,
                    "Kontrolle" => Color32::LIGHT_GREEN,
                    _ if q.genutzt => Color32::LIGHT_BLUE,
                    _ => RED,
                };
                if let Some(pt) = bild
                    .projektion
                    .as_ref()
                    .and_then(|f| f.bild(q.xyz, bild.pixel))
                {
                    p.line_segment([at(pt), o], (1., farbe));
                }
                for v in [Vec2::X, Vec2::Y] {
                    p.line_segment([o - 4. * v, o + 4. * v], (1.7, farbe));
                }
            }
        }
        if let Some(id) = treffer {
            if let Some((i, j)) = m.waende.iter().enumerate().find_map(|(i, w)| {
                let j = w.oeffnungen.iter().position(|o| o.id == id);
                (j.is_some() || w.id == id).then_some((i, j))
            }) {
                b.wahl(Some(i), j);
                b.eigenschaften = true;
            }
        }
    }
}

fn hoehe(ui: &mut Ui, b: &Bild) {
    if let Some(h) = &b.gelaende {
        ui.label(
            txt(crate::sprache::satz!(
                "Kamera {:+.2} m zum Gelände · {}",
                h.ueber_boden_m,
                if h.fest { "Festpunkt" } else { "vorläufig" }
            ))
            .color(if h.ueber_boden_m <= 0. { WARNUNG } else { SUB }),
        )
        .on_hover_text(crate::sprache::satz!(
            "DGM {:.2} m · Modellnull {:.2} m · Raster {:.2} m · {}. Kein gemessener Standort.",
            h.boden_m,
            h.modellnull_m,
            h.raster_m,
            h.stand
        ));
    }
}
fn versatz(ui: &mut Ui, b: &Bild) {
    for v in b.versatz() {
        let [x, y] = v.versatz_px;
        ui.label(txt(v.hinweis()).color(WARNUNG)).on_hover_text(crate::sprache::satz!(
            "Modell minus Bild · X {x:+.1} px, Y {y:+.1} px an {} Ecken. Rechts und unten positiv. Keine Verschiebung in Metern.",v.ecken));
    }
}
/// Die Bildzuordnung bleibt auch in der gemeinsamen Karte überprüfbar.
/// Bei einer Wahl im Agenten springt der Nutzer direkt ins Original.
fn zielblicke(
    ui: &mut Ui,
    s: &kamerabild::Serie,
    bild: Option<usize>,
    einheit: &str,
) -> Option<usize> {
    let mut neu = None;
    let q = s.bilder.iter().find(|q| Some(q.bild) == bild);
    for v in s.zielblicke() {
        if q.is_some_and(|q| !q.marken.iter().any(|m| m.rolle == "Ziel" && m.id == v.id)) {
            continue;
        }
        let gut = v.paar.as_ref().is_some_and(|p| !p.kanten().is_empty());
        ui.label(txt(v.hinweis()).color(if gut { SUB } else { WARNUNG }));
        if let Some(p) = v.paar {
            let [a, b] = p.bilder;
            let unit = if einheit == "m" {
                "m im Modell"
            } else {
                "relative Einheiten"
            };
            ui.horizontal_wrapped(|ui| {
                if bild.is_none() {
                    for n in [a, b] {
                        if ui.link(format!("#{n}")).clicked() {
                            neu = Some(n);
                        }
                    }
                }
                ui.label(txt(crate::sprache::satz!(
                    "Kameraabstand {:.2} {unit}",
                    p.basis
                )));
            });
            ui.push_id(("ziel",&v.id), |ui|ui.collapsing(crate::sprache::t("Prüfung der Ecken"),|ui|{
                ui.label(txt(crate::sprache::satz!("Gemeinsame Strahlen im Bildpaar #{a} und #{b}. Untergrenze {:.1}° mit Bildfehlern. Keine Maßkontrolle.",p.grenze_grad)));
                for (i,q) in p.ecken.iter().enumerate(){
                    let name=["Oben A","Oben B","Unten B","Unten A"][i];
                    let Some(q)=q else{ui.label(txt(crate::sprache::satz!("{name} · keine gemeinsame Marke")));continue;};
                    let grund=match q.rest_px{
                        Some([x,y])=>format!("Rest {x:.1} / {y:.1} px"),
                        None if q.winkel_grad<p.grenze_grad=>"Winkel zu klein".to_owned(),
                        None=>"Kein Schnitt vor beiden Kameras".to_owned(),
                    };
                    ui.label(txt(format!("{name} · {:.2}° · {grund}",q.winkel_grad)).color(if q.ausreichend{GUT}else{WARNUNG}));
                }
                ui.label(txt("A und B bezeichnen Anfang und Ende entlang der Wand. Die Probe bezieht sich auf das beste gemeinsame Paar im Durchgang."));
            }));
        }
    }
    neu
}

fn spuren(ui: &mut Ui, s: &kamerabild::Serie, n: usize) {
    for v in s.verbindungen.iter().filter(|v| v.bilder.contains(&n)) {
        let [a, b] = v.bilder;
        let info = if !v.konsistent {
            "Widerspruch"
        } else if v.gemeinsam {
            "Gemeinsam eingepasst"
        } else {
            "Einzeln geprüft"
        };
        ui.label(txt(format!("#{a} / #{b} · {info} · {:.1} → {:.1} px",v.vorher_px,v.nachher_px))
            .color(if v.konsistent {GUT} else {WARNUNG})).on_hover_text(crate::sprache::satz!(
            "{} Passpaare · {} Kontrollpaare · Grenze {:.1} px. Median des Sampson-Abstands der Kontrollpaare vor und nach der Orientierung. Punkte müssen vor beiden Kameras liegen.", v.passpaare,v.kontrollpaare,v.grenze_px));
    }
}
pub(in crate::app) fn auswahl(ui: &mut Ui, m: &Modell) -> Option<usize> {
    let s = m.kameralaeufe.last()?;
    let mut neu = None;
    let n = s.bilder.iter().filter(|b| b.projektion.is_some()).count();
    let aktuell = s.aktuell(m);
    let titel = format!("Bildabgleich · {n} von {} eingepasst", s.bilder.len());
    CollapsingHeader::new(bold(&titel, 13.))
        .id_salt(("kam", &s.lauf))
        .default_open(true)
        .show(ui, |ui| {
            if !aktuell {
                ui.label(
                    txt("Modell nachträglich geändert. Die Linien zeigen den früheren Stand.")
                        .color(WARNUNG),
                );
            }
            ui.label(txt("Eine Aufnahme öffnet das Original mit Modellkanten."));
            if !s.verbindungen.is_empty() {
                ui.collapsing(crate::sprache::t("Prüfung der Bildpaare"), |ui| {
                    for b in &s.bilder {
                        for v in &s.verbindungen {
                            if v.bilder[0] == b.bild {
                                let [a, b] = v.bilder;
                                ui.horizontal(|ui| {
                                    if ui.link(format!("#{a}")).clicked() {
                                        neu = Some(a);
                                    }
                                    if ui.link(format!("#{b}")).clicked() {
                                        neu = Some(b);
                                    }
                                    ui.label(
                                        txt(crate::sprache::satz!(
                                            "{} Paare · {:.1} → {:.1} px",
                                            v.kontrollpaare,
                                            v.vorher_px,
                                            v.nachher_px
                                        ))
                                        .color(if v.konsistent { GUT } else { WARNUNG }),
                                    );
                                });
                            }
                        }
                    }
                });
            }
            if s.bilder
                .iter()
                .any(|b| b.marken.iter().any(|q| q.rolle == "Ziel"))
            {
                ui.collapsing(crate::sprache::t("Blickwinkel und Nachaufnahme"), |ui| {
                    if let Some(n) = zielblicke(ui, s, None, &m.einheit) {
                        neu = Some(n);
                    }
                });
            }
            for v in s.versatz() {
                if ui.link(v.hinweis()).clicked() {
                    neu = Some(v.bild);
                }
            }
            for k in &s.korrekturen {
                ui.label(
                    bold(
                        format!("{} · {} {:+.3} {}", k.id, k.kante, k.abweichung, m.einheit),
                        13.,
                    )
                    .color(TEAL),
                );
                ui.label(txt(if k.angewandt {
                    &k.beleg
                } else {
                    crate::sprache::t("Unverändert")
                }));
                ui.label(txt(crate::sprache::satz!(
                    "Unsicherheit ±{:.3} {}",
                    k.unsicherheit,
                    m.einheit
                )));
                for v in &k.pruefung {
                    if ui
                        .link(format!(
                            "#{} · {:.1} → {:.1} px",
                            v.bild, v.vorher_px, v.nachher_px
                        ))
                        .clicked()
                    {
                        neu = Some(v.bild);
                    }
                }
            }
            for b in s.bilder.iter().filter(|b| b.projektion.is_some()) {
                if ui
                    .button(b.titel())
                    .on_hover_text(crate::ki::anzeigen(&b.befund))
                    .clicked()
                {
                    neu = Some(b.bild);
                }
            }
            if !s.offen.is_empty()
                || s.bilder
                    .iter()
                    .any(|b| b.projektion.as_ref().is_none_or(|p| !p.belastbar))
            {
                ui.collapsing(
                    crate::sprache::t("Offene Stellen und Nachaufnahmen"),
                    |ui| {
                        for t in &s.offen {
                            ui.label(txt(t));
                        }
                        for b in s
                            .bilder
                            .iter()
                            .filter(|b| b.projektion.as_ref().is_none_or(|p| !p.belastbar))
                        {
                            if ui.link(b.titel()).clicked() {
                                neu = Some(b.bild);
                            }
                            ui.label(txt(crate::ki::anzeigen(&b.befund)));
                        }
                    },
                );
            }
        });
    neu
}
