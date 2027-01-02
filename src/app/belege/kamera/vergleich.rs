//! Dieselben Originale und Zeitpunkte mit verschiedenen Kameralösungen prüfen.
//! Der zweite Stand bleibt separat. Für beide Anzeigen genügt eine Bilddatei.
use super::*;
use kamerabild::Serie;

pub(in crate::app) struct Bildvergleich {
    pub aktiv: bool,
    paare: Vec<(usize, usize)>,
    wahl: usize,
    original: bool,
    karte: Karte,
    ansicht: Anzeige,
    quelle: Vergleich,
    aktuell: [bool; 2],
    blick: [Blatt; 2],
}

fn gleiche_quelle(a: &Bild, b: &Bild) -> bool {
    a.sha == b.sha && a.zeit == b.zeit && a.pixel == b.pixel
}

fn guete(b: &Bild) -> usize {
    let Some(p) = &b.projektion else { return 0 };
    1 + usize::from(p.standort.is_some()) + 2 * usize::from(p.belastbar)
}

fn titel(ui: &mut Ui, m: &Modell, s: &Serie, aktuell: bool) {
    let lauf = m.protokoll.iter().rev().find(|q| q.id == s.lauf);
    let aufrufe = s.aufrufe(m);
    let stufe = match (aufrufe.first(), aufrufe.last()) {
        (Some(a), Some(b)) if a.anzeige() != b.anzeige() => {
            format!("{} → {}", a.anzeige(), b.anzeige())
        }
        (_, Some(a)) => a.anzeige(),
        _ => "Bildabgleich".to_owned(),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(bold(stufe, 20.).color(TEAL))
            .on_hover_text(crate::ki::anzeigen(&s.lauf));
        if let Some(l) = lauf.filter(|l| !l.aufrufe.is_empty()) {
            let sec = aufrufe
                .iter()
                .map(|q| q.dauer_ms as f64 / 1000.)
                .sum::<f64>()
                .round() as u64;
            ui.label(txt(format!(
                "{} · {} min {:02} s",
                if aufrufe.len() == 1 {
                    "1 Aufruf".to_owned()
                } else {
                    if aufrufe.len() > l.aufrufe.len() {
                        "Marken + neue Kontrolle".to_owned()
                    } else {
                        format!("{} Aufrufe", aufrufe.len())
                    }
                },
                sec / 60,
                sec % 60
            )))
            .on_hover_text(format!(
                "{}\n{}",
                crate::ki::anzeigen(&l.auftrag),
                aufrufe
                    .iter()
                    .map(|q| format!(
                        "{} · {} · {:.0} s",
                        crate::ki::anzeigen(&q.schritt),
                        q.anzeige(),
                        q.dauer_ms as f64 / 1000.
                    ))
                    .collect::<Vec<_>>()
                    .join("\n")
            ));
        }
        if !aktuell {
            ui.label(txt("Archivstand").color(WARNUNG));
        }
    });
    let count = |drei: bool, ok: bool| {
        s.bilder
            .iter()
            .flat_map(|b| &b.projektion)
            .filter(|p| p.standort.is_some() == drei && (!ok || p.belastbar))
            .count()
    };
    let (raum, ebene) = (count(true, false), count(false, false));
    let offen = s.bilder.len() - raum - ebene;
    ui.label(bold(
        crate::sprache::satz!("{raum} Kamerastände · {ebene} Ebenen · {offen} offen"),
        14.,
    ));
    let n = s.korrekturen.iter().filter(|k| k.angewandt).count();
    ui.label(txt(crate::sprache::satz!(
        "Kontrolle bestanden · {} von {raum} in 3D · {} von {ebene} in der Ebene · {n} Änderungen",
        count(true, true),
        count(false, true)
    )));
}

#[derive(Clone, Copy)]
struct Karte {
    nah: bool,
    zoom: f32,
    pan: Vec2,
}
impl Default for Karte {
    fn default() -> Self {
        Self {
            nah: false,
            zoom: 1.,
            pan: Vec2::ZERO,
        }
    }
}
/// Eine gemeinsame Zeichenfläche verhindert, dass die beiden Standpunkte
/// durch das individuelle Einpassen scheinbar zusammenfallen.
struct Rahmen {
    mitte: Punkt,
    groesse: Punkt,
    karte: Karte,
}
impl Rahmen {
    fn neu(m: &Modell, serien: [&Serie; 2], bilder: [&Bild; 2], karte: Karte) -> Self {
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for q in m.waende.iter().flat_map(|w| [w.a, w.b]).chain(
            serien
                .into_iter()
                .flat_map(|s| &s.bilder)
                .filter_map(|b| b.projektion.as_ref()?.standort.map(|[x, y, _]| [x, y])),
        ) {
            for j in 0..2 {
                min[j] = min[j].min(q[j]);
                max[j] = max[j].max(q[j]);
            }
        }
        let mut groesse: Punkt = std::array::from_fn(|j| (max[j] - min[j]).max(0.1));
        if karte.nah {
            // Fokussiere die beiden tatsächlichen Orte im *selben* Ausschnitt.
            // Ein identischer Standpunkt in beiden Lösungen muss sich decken.
            let p = bilder.map(|b| b.projektion.as_ref().and_then(|v| v.standort));
            if let Some(&ort) = p.iter().flatten().next() {
                let fenster = groesse[0].max(groesse[1]) / 50.;
                let q = p[1].unwrap_or(ort);
                for i in 0..2 {
                    min[i] = ort[i].min(q[i]);
                    max[i] = ort[i].max(q[i]);
                    groesse[i] = (max[i] - min[i] + fenster).max(0.01);
                }
            }
        }
        Self {
            mitte: std::array::from_fn(|j| (max[j] + min[j]) * 0.5),
            groesse,
            karte,
        }
    }
    fn karte(
        &self,
        ui: &mut Ui,
        m: &Modell,
        s: &Serie,
        aktiv: usize,
        h: f32,
        neu: &mut Karte,
    ) -> Option<usize> {
        let (r, antwort) =
            ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
        let p = ui.painter_at(r);
        p.rect_filled(r, 6., PAPER);
        let k = ((r.width() - 60.) / self.groesse[0] as f32)
            .min((r.height() - 54.) / self.groesse[1] as f32)
            .max(0.01)
            * self.karte.zoom;
        let alt = self.karte;
        if antwort.dragged() {
            neu.pan = alt.pan + antwort.drag_delta();
        }
        if antwort.double_clicked() {
            *neu = Karte::default();
        }
        if let Some(cursor) = antwort.hover_pos() {
            let del = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
            if del.abs() > 0. {
                neu.zoom = (alt.zoom * (del * 0.004).exp()).clamp(0.35, 100.);
                neu.pan = alt.pan + (cursor - r.center() - alt.pan) * (1. - neu.zoom / alt.zoom);
            }
        }
        let ort = |[x, y]: Punkt| {
            r.center() + alt.pan + vec2((x - self.mitte[0]) as f32, (y - self.mitte[1]) as f32) * k
        };
        for w in &m.waende {
            p.line_segment([ort(w.a), ort(w.b)], (1.7, Color32::from_rgb(80, 100, 122)));
        }
        let mut treffer = (17., None);
        let mut beschriftet = Vec::<Rect>::new();
        let mut standorte = vec![];
        for b in s
            .bilder
            .iter()
            .filter(|b| b.bild != aktiv)
            .chain(s.bilder.iter().filter(|b| b.bild == aktiv))
        {
            let Some(v) = &b.projektion else { continue };
            let Some([x, y, _]) = v.standort else {
                continue;
            };
            let pos = ort([x, y]);
            let ausgewaehlt = b.bild == aktiv;
            if r.shrink(5.).contains(pos) && (alt.nah || alt.zoom >= 2.) {
                standorte.push((pos, b));
            }
            let farbe = if v.belastbar { TEAL } else { WARNUNG };
            if ausgewaehlt {
                for q in b
                    .marken
                    .iter()
                    .filter(|q| q.genutzt || q.rolle == "Ziel" || q.rolle == "Kontrolle")
                {
                    let ziel = ort([q.xyz[0], q.xyz[1]]);
                    let (c, b) = match q.rolle.as_str() {
                        "Ziel" => (Color32::from_rgb(184, 52, 119), 1.7),
                        "Kontrolle" => (GUT, 1.3),
                        _ => (farbe.gamma_multiply(0.36), 1.),
                    };
                    p.line_segment([pos, ziel], (b, c));
                    p.circle_filled(ziel, 2., c);
                }
                p.circle_stroke(pos, 13., (1.2, farbe));
            }
            p.circle_filled(pos, if ausgewaehlt { 10. } else { 5. }, farbe);
            if ausgewaehlt {
                p.text(
                    pos,
                    Align2::CENTER_CENTER,
                    b.bild.to_string(),
                    FontId::proportional(if b.bild > 99 { 9. } else { 12. }),
                    WHITE,
                );
            }
            if let Some(pt) = antwort.hover_pos() {
                let d = pos.distance(pt);
                if d < treffer.0 {
                    treffer = (d, Some(b.bild));
                }
            }
        }
        // Ein Maßstab in den Einheiten des Aufmaßes. Die Beschriftung darf
        // nie die tatsächlichen Kamerapunkte unter sich verdecken.
        let breite = (r.width() * 0.22).min(110.);
        let stufe = 10_f32.powf((breite / k).log10().floor());
        let d = if 5. * stufe * k <= breite {
            5. * stufe
        } else if 2. * stufe * k <= breite {
            2. * stufe
        } else {
            stufe
        };
        let pos = r.left_bottom() + vec2(12., -12.);
        let leiste = Rect::from_min_size(pos - vec2(5., 21.), vec2(d * k + 16., 28.));
        if standorte
            .iter()
            .all(|&(q, _)| !leiste.expand(10.).contains(q))
        {
            p.rect_filled(leiste, 4., PAPER);
            let name = if m.einheit == "m" {
                if d < 1. {
                    format!("{:.1} cm", d * 100.)
                } else {
                    format!("{d} m")
                }
            } else {
                format!("{d} rel.")
            };
            p.text(
                pos - vec2(0., 2.),
                Align2::LEFT_BOTTOM,
                name,
                FontId::proportional(11.),
                INK,
            );
            p.line_segment([pos, pos + vec2(k * d, 0.)], (2., INK));
            beschriftet.push(leiste);
        }
        for &(pos, b) in standorte.iter().rev() {
            let [x, y, z] = b.projektion.as_ref().unwrap().standort.unwrap();
            let name = format!("#{}", b.bild);
            let farbe = if b.projektion.as_ref().unwrap().belastbar {
                TEAL
            } else {
                WARNUNG
            };
            for delta in [
                vec2(0., -37.),
                vec2(0., 37.),
                vec2(45., -30.),
                vec2(-45., 30.),
                vec2(45., 30.),
                vec2(-45., -30.),
                vec2(0., -69.),
                vec2(0., 69.),
            ] {
                let ziel = pos + delta;
                let label = Rect::from_center_size(ziel, vec2(44., 21.));
                if !r.shrink(3.).contains_rect(label)
                    || beschriftet.iter().any(|q| q.expand(2.).intersects(label))
                    || standorte
                        .iter()
                        .any(|&(q, _)| label.expand(13.).contains(q))
                {
                    continue;
                }
                p.line_segment([pos + delta.normalized() * 13., ziel], (1., farbe));
                p.rect_filled(label, 4., WHITE);
                p.text(
                    ziel,
                    Align2::CENTER_CENTER,
                    &name,
                    FontId::proportional(12.),
                    farbe,
                );
                beschriftet.push(label);
                if let Some(pt) = antwort.hover_pos().filter(|q| label.contains(*q)) {
                    treffer = (0., Some(b.bild));
                    p.text(
                        pt + vec2(0., 14.),
                        Align2::CENTER_TOP,
                        format!("X {x:.2} · Y {y:.2} · Z {z:.2}"),
                        FontId::proportional(12.),
                        INK,
                    );
                }
                break;
            }
        }
        if let Some(n) = treffer.1 {
            if antwort.clicked() {
                return Some(n);
            }
            antwort.on_hover_text(crate::sprache::satz!("#{n} · Aufnahme wählen"));
        }
        None
    }
}

fn kennwerte(ui: &mut Ui, b: &Bild, m: &Modell) {
    let farbe = if b.projektion.as_ref().is_some_and(|p| p.belastbar) {
        GUT
    } else {
        WARNUNG
    };
    ui.label(bold(b.titel(), 14.).color(farbe));
    if let Some(p) = &b.projektion {
        let ort = if let Some([x, y, z]) = p.standort {
            format!("X {x:.2} · Y {y:.2} · Z {z:.2} {}", m.einheit)
        } else {
            "Nur Fassadenebene".into()
        };
        ui.label(txt(crate::sprache::satz!(
            "{ort} · {} Passpunkte · {} Kontrollen",
            p.passpunkte,
            p.kontrollen
        )))
        .on_hover_text(&p.optik);
    }
    ui.label(txt(crate::ki::anzeigen(&b.befund)));
    let ziele = b
        .marken
        .iter()
        .filter(|q| q.rolle == "Ziel")
        .map(|q| q.id.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    if !ziele.is_empty() {
        ui.label(txt(crate::sprache::satz!(
            "Prüfbereich · {}",
            ziele.into_iter().collect::<Vec<_>>().join(", ")
        )));
    }
}

/// Die beiden Projektstände dürfen nur dieselbe Aufnahme übereinanderlegen.
/// Eine andere Clipzeit gilt selbst bei gleicher Datei als andere Aufnahme.
impl Bildvergleich {
    pub fn neu(a: &Modell, b: &Modell, standard: bool) -> Option<Self> {
        let (s, t) = (a.kameralaeufe.last()?, b.kameralaeufe.last()?);
        if s.basis != t.basis || s.lauf == t.lauf {
            return None;
        }
        let mut paare = vec![];
        for (i, p) in s.bilder.iter().enumerate() {
            let mut passend = t
                .bilder
                .iter()
                .enumerate()
                .filter(|(_, r)| gleiche_quelle(p, r));
            if let Some((j, _)) = passend.next() {
                if passend.next().is_none() {
                    paare.push((i, j));
                }
            }
        }
        let wahl = paare
            .iter()
            .enumerate()
            .max_by_key(|(_, &(i, j))| {
                let (p, r) = (&s.bilder[i], &t.bilder[j]);
                let (x, y) = (guete(p), guete(r));
                (
                    x.min(y),
                    x + y,
                    p.marken
                        .iter()
                        .chain(&r.marken)
                        .filter(|m| m.rolle == "Ziel")
                        .count(),
                    std::cmp::Reverse(i),
                )
            })?
            .0;
        let aktuell = [s.aktuell(a), t.aktuell(b)];
        let aktiv = standard
            && aktuell == [true, true]
            && paare.len() == s.bilder.len()
            && paare.len() == t.bilder.len();
        Some(Self {
            aktiv,
            paare,
            wahl,
            original: false,
            karte: Karte::default(),
            ansicht: Anzeige {
                netz: true,
                ..Default::default()
            },
            quelle: Vergleich::default(),
            aktuell,
            blick: [Blatt::default(), Blatt::default()],
        })
    }
    pub fn hat_standort(&self, a: &Modell, b: &Modell) -> bool {
        let (i, j) = self.paare[self.wahl];
        a.kameralaeufe
            .last()
            .and_then(|s| s.bilder.get(i))
            .into_iter()
            .chain(b.kameralaeufe.last().and_then(|s| s.bilder.get(j)))
            .any(|b| b.projektion.as_ref().is_some_and(|p| p.standort.is_some()))
    }
    pub fn wartet(&self) -> bool {
        self.aktiv && self.original && self.quelle.laden.is_some()
    }
    pub fn oeffnen(&mut self, a: &Modell, n: usize, kartendetail: bool) -> bool {
        if self.aktuell != [true, true] {
            return false;
        }
        if let Some(s) = a.kameralaeufe.last() {
            if let Some(i) = self.paare.iter().position(|&(i, _)| s.bilder[i].bild == n) {
                self.aktiv = true;
                self.wahl = i;
                self.original = !kartendetail;
                self.karte = Karte {
                    nah: kartendetail,
                    ..Default::default()
                };
                return true;
            }
        }
        false
    }

    pub fn zeigen(&mut self, ui: &mut Ui, a: &Modell, b: &Modell, datei: Option<&Path>) {
        let (Some(s), Some(t)) = (a.kameralaeufe.last(), b.kameralaeufe.last()) else {
            return;
        };
        let serien = [s, t];
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.original, false, crate::sprache::t("Standorte"));
            if self.aktuell == [true, true] {
                ui.selectable_value(&mut self.original, true, crate::sprache::t("Im Original"));
            }
            ui.separator();
            if ui.add_enabled(self.wahl > 0, Button::new("<")).clicked() {
                self.wahl -= 1;
            }
            let n = s.bilder[self.paare[self.wahl].0].bild;
            ComboBox::from_id_salt("kamera-paar")
                .width(134.)
                .selected_text(crate::sprache::satz!("Aufnahme #{n}"))
                .show_ui(ui, |ui| {
                    for (nr, &(i, j)) in self.paare.iter().enumerate() {
                        let (p, q) = (&s.bilder[i], &t.bilder[j]);
                        let label = |b: &Bild| match guete(b) {
                            0 => "offen",
                            1 => "Ebene?",
                            2 => "3D?",
                            3 => "Ebene",
                            _ => "3D",
                        };
                        ui.selectable_value(
                            &mut self.wahl,
                            nr,
                            format!("#{} · {} / {}", p.bild, label(p), label(q)),
                        );
                    }
                });
            if ui
                .add_enabled(self.wahl + 1 < self.paare.len(), Button::new(">"))
                .clicked()
            {
                self.wahl += 1;
            }
            if self.original {
                ui.toggle_value(&mut self.ansicht.netz, crate::sprache::t("Modellkanten"));
                ui.toggle_value(&mut self.ansicht.punkte, crate::sprache::t("Bildmarken"));
                if ui.button(crate::sprache::t("Einpassen")).clicked() {
                    self.quelle.zoom = 1.;
                    self.quelle.pan = Vec2::ZERO;
                }
            } else {
                let raum = self.hat_standort(a, b);
                if ui
                    .add_enabled(
                        raum,
                        Button::new(crate::sprache::t("Kameras vergrößern"))
                            .selected(self.karte.nah && raum),
                    )
                    .clicked()
                {
                    self.karte = Karte {
                        nah: !self.karte.nah,
                        ..Default::default()
                    };
                }
                if ui.button(crate::sprache::t("Einpassen")).clicked() {
                    self.karte = Karte::default();
                }
            }
            ui.label(txt(crate::sprache::satz!(
                "{} identische Aufnahmen · gleiche Ausgangsgeometrie",
                self.paare.len()
            )));
        });
        let (i, j) = self.paare[self.wahl];
        let bilder = [&s.bilder[i], &t.bilder[j]];
        let modelle = [a, b];
        let mut auswahl = None;
        let h = (ui.available_height() - 251.).clamp(168., 700.);
        if self.original {
            let idx = bilder[0].bild;
            let belege = bildfolge(&a.quellen);
            let Some(orig) = belege.get(idx - 1) else {
                return;
            };
            if self.quelle.nummer != idx {
                self.quelle.wechsel(idx);
            }
            self.quelle.laden(orig, datei, ui.ctx());
        }
        if self.aktuell != [true, true] {
            ui.label(txt("Das Modell wurde nachträglich geändert. Die Kameras gehören zum früheren Stand.").color(WARNUNG));
        }
        let rahmen = Rahmen::neu(a, serien, bilder, self.karte);
        ui.separator();
        let pan = self.quelle.pan;
        let zoom = self.quelle.zoom;
        ScrollArea::vertical().id_salt("paarwerte").drag_to_scroll(false).show(ui,|ui|{
            ui.columns(2,|spalten|{
                for (k,ui) in spalten.iter_mut().enumerate(){
                    let (m,s,bild)=(modelle[k],serien[k],bilder[k]);
                    let start=ui.cursor().min.y;
                    titel(ui,m,s,self.aktuell[k]);
                    ui.add_space((start+if ui.available_width()>=460.{89.}else{118.}-ui.cursor().min.y).max(5.));
                    if self.original {
                        let (r,antwort)=ui.allocate_exact_size(vec2(ui.available_width(),h),Sense::click_and_drag());
                        let p=ui.painter_at(r);
                        p.rect_filled(r,5.,PAPER);
                        if let Some(texture)=&self.quelle.bild{
                            let size=texture.size_vec2();
                            let fit=(r.width()/size.x).min(r.height()/size.y);
                            if antwort.dragged(){self.quelle.pan=pan+antwort.drag_delta();}
                            if let Some(cursor)=antwort.hover_pos(){
                                let del=ui.input_mut(|i|std::mem::take(&mut i.smooth_scroll_delta.y));
                                if del.abs()>0.{
                                    self.quelle.zoom=(zoom*(del*0.004).exp()).clamp(0.35,40.);
                                    self.quelle.pan=pan+(cursor-r.center()-pan)*(1.-self.quelle.zoom/zoom);
                                }
                            }
                            let area=Rect::from_center_size(r.center()+pan,size*fit*zoom);
                            p.image(texture.id(),area,Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)),WHITE);
                            let at=|[x,y]:Punkt|area.min+vec2(x as f32,y as f32)*area.size();
                            let pt=antwort.interact_pointer_pos().filter(|q|antwort.clicked()&&area.contains(*q));
                            self.ansicht.malen(&p.with_clip_rect(area.intersect(r)),bild,m,&mut self.blick[k],&at,pt);
                            if pt.is_some(){
                                let (i,j)=(self.blick[k].wand,self.blick[k].loch);
                                if let Some((i,_))=i.and_then(|i|m.waende.get(i).map(|w|(i,w))).filter(|(i,w)|modelle[1-k].waende.get(*i).is_some_and(|v|w.id==v.id)){
                                    if let Some(j)=j.filter(|&j|m.waende[i].oeffnungen.get(j).map(|o|&o.id)==modelle[1-k].waende[i].oeffnungen.get(j).map(|o|&o.id)){
                                        self.blick[1-k].wahl(Some(i),Some(j));
                                    }else{self.blick[1-k].wahl(Some(i),None);}
                                }
                            }
                        } else {
                            p.text(r.center(),Align2::CENTER_CENTER,if self.quelle.fehler.is_empty(){crate::sprache::t("Original wird geladen …")}else{crate::sprache::t("Original fehlt")},FontId::proportional(14.),SUB);
                        }
                    } else if let Some(n)=rahmen.karte(ui,m,s,bild.bild,h,&mut self.karte) {
                        auswahl=self.paare.iter().position(|&(i,j)|s.bilder[if k==0{i}else{j}].bild==n);
                    }
                    ui.add_space(6.);
                    kennwerte(ui,bild,m);
                    hoehe(ui,bild);
                    versatz(ui,bild);
                    ui.push_id(("zielblick",k),|ui|zielblicke(ui,s,Some(bild.bild),&m.einheit));
                    if s.verbindungen.iter().any(|v|v.bilder.contains(&bild.bild)){
                        ui.push_id(("spuren",k),|ui|ui.collapsing(crate::sprache::t("Gemeinsame Bildmerkmale"),|ui|spuren(ui,s,bild.bild)));
                    }
                }
            });
            if self.original && !self.quelle.fehler.is_empty(){ui.label(txt(&self.quelle.fehler).color(RED));}
            ui.separator();
            if let Some(zeit)=&bilder[0].zeit{ui.label(txt(zeit));}
            ui.label(txt(if self.original{crate::sprache::t("Ziehen und Mausrad verändern beide Ausschnitte. Wandkanten türkis, Öffnungen pink, Auswahl gelb.")}
                else{crate::sprache::t("Punkt oder Bildnummer wählen. Mausrad und Ziehen bewegen beide Karten, Doppelklick passt sie ein. Türkis steht für bestandene Kontrollen, Orange für vorläufige Standorte.")}));
            ui.label(txt("Pixelwerte beziehen sich auf die je Durchgang gewählten Pass- und Kontrollpunkte. Verschiedene Punkte erlauben keinen direkten Genauigkeitsvergleich. Kein Maßnachweis.").color(SUB));
        });
        if let Some(i) = auswahl {
            self.wahl = i;
        }
    }
}
