//! Die Prüfbelege haben Vorrang vor allgemeinen Zuordnungen einer Fassade.
//! Die Bildlupe verändert nur den Ausschnitt der geprüften Originaldatei.
use super::*;

struct Bezug<'a> {
    id: &'a str,
    bilder: &'a [usize],
    beleg: &'a str,
    status: &'a str,
}

fn belege<'a>(b: &Blatt, m: &'a Modell) -> Option<Bezug<'a>> {
    if let Some(i) = b.detail {
        let d = m.ausbau.as_ref()?.details.get(i)?;
        let s = d.sonnenschutz.as_ref()?;
        return Some(Bezug {
            id: &d.name,
            bilder: &s.bilder,
            beleg: &s.beleg,
            status: "Sonnenschutz",
        });
    }
    let w = b.objekt(m)?;
    if let Some(j) = b.loch {
        let o = w.oeffnungen.get(j)?;
        let f = m.fensterpruefung(&o.id)?;
        if f.wand != w.id || f.bilder.is_empty() {
            return None;
        }
        return Some(Bezug {
            id: &o.id,
            bilder: &f.bilder,
            beleg: &f.beleg,
            status: if f.feld_veraendert(m, &o.id) {
                "Früherer Befund · geändert"
            } else {
                &f.befund
            },
        });
    }
    if let Some(l) = m.luecke(&w.id).filter(|l| !l.bilder.is_empty()) {
        return Some(Bezug {
            id: &w.id,
            bilder: &l.bilder,
            beleg: &l.beleg,
            status: l.status(m).text(),
        });
    }
    let a = &m.ausladungen[m.letzte_ausladung(&w.id)?].auftrag;
    Some(Bezug {
        id: &w.id,
        bilder: &a.bilder,
        beleg: &a.beleg,
        status: "Balkontiefe",
    })
}
pub(super) fn erste(b: &Blatt, m: &Modell) -> Option<usize> {
    belege(b, m)?.bilder.first().copied()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ausschnitt {
    pixel: [u32; 2],
    feld: [u32; 4],
}
impl Ausschnitt {
    // Die Pixelmaße stehen seit der Einführung der Bildlupe im Prüfprotokoll.
    // Unbekannte Formate und unvollständige Einträge nicht interpretieren.
    fn protokoll(s: &str, bild: usize) -> Option<(usize, Self, &str)> {
        let mut f = s.splitn(5, " · ");
        let nr = f.next()?.strip_prefix("Lupe ")?.parse::<usize>().ok()?;
        let original = f
            .next()?
            .strip_prefix("Original #")?
            .parse::<usize>()
            .ok()?;
        if bild == 0 || original != bild || !(1..=16).contains(&nr) {
            return None;
        }
        fn paar(v: &str, trenner: char) -> Option<[u32; 2]> {
            let (a, b) = v.split_once(trenner)?;
            Some([a.parse().ok()?, b.parse().ok()?])
        }
        let [w, h] = paar(f.next()?.strip_suffix(" px")?, '×')?;
        let (anfang, groesse) = f
            .next()?
            .strip_prefix("ab (")?
            .strip_suffix(" px")?
            .split_once("), ")?;
        let [x, y] = paar(anfang, ',')?;
        let [dx, dy] = paar(groesse, '×')?;
        let grund = f.next()?.trim();
        if dx < 8
            || dy < 8
            || x.checked_add(dx)? > w
            || y.checked_add(dy)? > h
            || grund.is_empty()
            || grund.len() > 1024
        {
            return None;
        }
        Some((
            nr,
            Self {
                pixel: [w, h],
                feld: [x, y, dx, dy],
            },
            grund,
        ))
    }
    pub(super) fn ansicht(self, size: Vec2, platz: Vec2) -> Option<(f32, Vec2)> {
        let [w, h] = self.pixel.map(|q| q as f32);
        let [x, y, dx, dy] = self.feld.map(|q| q as f32);
        let skala = (size.x / w).min(size.y / h);
        if skala <= 0. || (size.x - w * skala).abs() > 2. || (size.y - h * skala).abs() > 2. {
            return None;
        }
        let fit = (platz.x / size.x).min(platz.y / size.y);
        let rahmen = vec2(dx / w, dy / h) * size * fit;
        let zoom = (0.88 * (platz.x / rahmen.x).min(platz.y / rahmen.y)).clamp(1., 40.);
        let mitte = vec2((x + dx * 0.5) / w, (y + dy * 0.5) / h);
        Some((zoom, (Vec2::splat(0.5) - mitte) * size * (fit * zoom)))
    }
}
pub(super) fn zeile(
    ui: &mut Ui,
    m: &Modell,
    b: &Blatt,
    idx: &mut usize,
    folge: &[Aufnahme],
    lupe: &mut Option<Ausschnitt>,
) {
    let bezug = belege(b, m);
    let bild = *idx;
    let lupen = m
        .protokoll
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, lauf)| lauf.bilder.contains(&bild))
        .flat_map(|(k, lauf)| {
            lauf.ueberlagerungen.iter().filter_map(move |s| {
                let (n, a, t) = Ausschnitt::protokoll(s, bild)?;
                Some((k + 1, n, a, t))
            })
        })
        .collect::<Vec<_>>();
    if bezug.is_none() && lupen.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui|{
        if let Some(q)=bezug{
            let max=(ui.available_width()*0.43).max(64.);
            let titel=format!("{} · {}",q.id,q.status);
            ui.add_sized([max,20.],Label::new(bold(&titel,12.).color(TEAL)).truncate()).on_hover_text(format!("{titel}\n{}",q.beleg));
            let schalter=|ui:&mut Ui,i:usize,idx:&mut usize|{
                if let Some(r)=i.checked_sub(1).and_then(|j|folge.get(j)){
                    if ui.selectable_label(*idx==i, format!("#{i}")).on_hover_text(r.zeit.as_ref().unwrap_or(&r.name)).clicked(){
                        *idx=i;return true;
                    }
                }
                false
            };
            for &i in q.bilder.iter().take(4){schalter(ui,i,idx);}
            if q.bilder.len()>4{
                ui.menu_button(format!("+{}",q.bilder.len()-4),|ui|{
                    ScrollArea::vertical().max_height(240.).show(ui,|ui|{
                        for &i in q.bilder.iter().skip(4){
                            if schalter(ui,i,idx){ui.close_menu()}
                        }
                    });
                });
            }
        }
        if *idx==bild && !lupen.is_empty() {
            ui.menu_button(crate::sprache::satz!("Bildlupe · {}",lupen.len()),|ui|{
                ui.set_max_width(360.);
                ui.label(txt("Ausschnitte vom KI-Agenten zu diesem Original. Die Fragen sind keine bestätigten Befunde."));
                ScrollArea::vertical().id_salt("ausschnitte").max_height(320.).show(ui,|ui|{
                    for &(lauf,nr,a,t) in &lupen{
                        let titel=format!("{lauf} · Lupe {nr}   {t}");
                        if ui.add(Button::new(titel).wrap().frame(false)).clicked(){
                            *lupe=Some(a);
                            ui.close_menu()
                        }
                    }
                });
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_und_lupe_bleiben_am_einzelbefund() {
        let text =
            "Lupe 4 · Original #2 · 1200×1600 px · ab (100,450), 600×200 px · Rahmen · unten";
        let (n, a, frage) = Ausschnitt::protokoll(text, 2).unwrap();
        assert_eq!((n, frage), (4, "Rahmen · unten"));
        assert!(Ausschnitt::protokoll(text, 3).is_none());
        assert!(Ausschnitt::protokoll(&text.replace("(100,", "(4294967294,"), 2).is_none());
        assert!(a.ansicht(vec2(1600., 1200.), Vec2::splat(500.)).is_none());
        let (z, pan) = a.ansicht(vec2(600., 800.), vec2(600., 800.)).unwrap();
        assert!((z - 1.76).abs() < 0.0001);
        assert!((pan - vec2(100., 125.) * z).length() < 0.001);
        let mut m = Modell::default();
        let mut w = crate::atelier::Wand::default();
        w.id = "Achse".into();
        w.quelle = "Bild #1".into();
        let o = crate::atelier::Oeffnung {
            id: "Fenster".into(),
            quelle: "Bild #1".into(),
            ..Default::default()
        };
        w.oeffnungen.push(o.clone());
        m.fensterbuch.push(crate::atelier::fenster::Eintrag {
            wand: w.id.clone(),
            achse: [w.a, w.b],
            einheit: m.einheit.clone(),
            befund: "offen".into(),
            beleg: "Rahmen".into(),
            bilder: vec![2],
            vorher: o.clone(),
            nachher: vec![o],
            stil: vec![],
            ohne_ausbau: true,
        });
        m.waende.push(w);
        let mut b = Blatt::default();
        b.wahl(Some(m.waende.len() - 1), Some(0));
        assert_eq!(Vergleich::nummer(&b, &m), 2);
        b.wahl(b.wand, None);
        assert_eq!(Vergleich::nummer(&b, &m), 1);
    }
}
