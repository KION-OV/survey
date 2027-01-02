//! Aufnahmen neben der Zeichnung und perspektivisch entzerrte Planunterlage.
//! Pfade stammen ausschließlich aus der aktuellen Dateiauswahl oder aus dem
//! lokalen Begleitordner. Die Projektdatei enthält keine absoluten Pfade.
use super::*;
mod bildmass;
mod kamera;
mod lupe;
use crate::atelier::{
    agentenlauf,
    bildbezug::{bildfolge, Aufnahme, Bildbezug, Entzerrung, Fassade, Passpunkt},
    zeichnung::{Blatt, Sicht, Unterlage},
    Modell, Punkt,
};
pub(super) use kamera::{auswahl as kameraauswahl, vergleich::Bildvergleich};
struct Laden {
    rx: Receiver<Result<ColorImage, String>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Laden {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
#[derive(Default)]
pub(super) struct Vergleich {
    pub aktiv: bool,
    lupe: Option<lupe::Ausschnitt>,
    nummer: usize,
    quelle: Option<Aufnahme>,
    kamera: kamera::Anzeige,
    ordner: Option<PathBuf>,
    pfade: Vec<PathBuf>,
    laden: Option<Laden>,
    bild: Option<TextureHandle>,
    fehler: String,
    zoom: f32,
    pan: Vec2,
    pub durchlicht: bool,
    opazitaet: f32,
    messen: bool,
    ablesung: Option<bildmass::Ablesung>,
    pub messziel: Option<crate::atelier::messbuch::Ziel>,
    uv: Option<Punkt>,
    x: String,
    y: String,
    kontrolle: bool,
    korrektur: Option<usize>,
    achse: Option<Fassade>,
    ebene: usize,
}
fn aus_text(s: &str) -> Option<usize> {
    s.split('#')
        .nth(1)?
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}
/// Nur die Wandebene des gewählten Bezugs projizieren. Ein Fenster in einem
/// Rücksprung braucht seine eigene Einpassung, auch bei gleicher Blickrichtung.
fn fassadennetz(
    p: &Painter,
    a: &Fassade,
    fit: &Entzerrung,
    m: &Modell,
    b: &Blatt,
    at: &impl Fn(Punkt) -> Pos2,
    maus: Option<Pos2>,
) -> Option<(usize, usize)> {
    let mut treffer = None;
    for (ix, w) in m.waende.iter().enumerate() {
        let (Some(s), Some(t), Some(z), Some(h)) = (
            a.station(w.a),
            a.station(w.b),
            m.wandfuss(w).map(|h| h - m.dz(&a.staffel)),
            m.wandhoehe(w),
        ) else {
            continue;
        };
        let zeige = |x: f64, y: f64, u: f64, v: f64, f: Color32, d: f32| {
            let ring = [[x, -y], [u, -y], [u, -v], [x, -v]];
            let pix: Option<Vec<_>> = ring.into_iter().map(|q| fit.bild(q).map(at)).collect();
            let Some(pix) = pix else { return false };
            let inside = maus.is_some_and(|q| {
                let mut links = true;
                let mut rechts = true;
                for j in 0..4 {
                    let r = pix[(j + 1) % 4] - pix[j];
                    let k = q - pix[j];
                    let det = r.x * k.y - r.y * k.x;
                    links &= det <= 0.;
                    rechts &= det >= 0.;
                }
                links || rechts
            });
            p.add(Shape::closed_line(
                pix.clone(),
                Stroke::new(d + 1.6, NAVY.gamma_multiply(0.65)),
            ));
            p.add(Shape::closed_line(pix, Stroke::new(d, f)));
            inside
        };
        let selektiert = b.wand == Some(ix);
        zeige(
            s,
            z,
            t,
            z + h,
            if selektiert {
                WHITE
            } else {
                WHITE.gamma_multiply(0.7)
            },
            1.,
        );
        for (j, o) in w.oeffnungen.iter().enumerate() {
            let (Some(k), Some(g)) = (o.bruestung, o.hoehe) else {
                continue;
            };
            let aktiv = selektiert && b.loch == Some(j);
            let start = s + (t - s).signum() * o.ab;
            if zeige(
                start,
                z + k,
                start + (t - s).signum() * o.breite,
                z + k + g,
                if aktiv { Color32::YELLOW } else { AQUA },
                if aktiv { 2.6 } else { 1.6 },
            ) {
                treffer = Some((ix, j));
            }
        }
    }
    treffer
}
impl Vergleich {
    pub fn wartet(&self) -> bool {
        self.aktiv && self.laden.is_some()
    }
    pub fn start(&mut self, b: &mut Blatt, m: &Modell, n: usize, durchlicht: bool) {
        self.anzeigen(b, m);
        self.wechsel(n);
        self.kamera.netz = durchlicht && m.kamerabild(n).is_some();
        self.durchlicht = durchlicht && !self.kamera.netz;
    }
    fn wechsel(&mut self, n: usize) {
        self.nummer = n;
        self.ablesung = None;
        self.lupe = None;
        self.kamera = Default::default();
        self.quelle = None;
        self.bild = None;
        self.laden = None;
        self.fehler.clear();
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.uv = None;
        self.korrektur = None;
        self.achse = None;
        self.x.clear();
        self.y.clear();
        self.kontrolle = false;
    }
    fn nummer(b: &Blatt, m: &Modell) -> usize {
        if let Some(n) = lupe::erste(b, m) {
            return n;
        }
        let w = b.objekt(m);
        if let Some(b) = w.and_then(|w| {
            m.bildbezuege.iter().find(|q| {
                q.fassade
                    .as_ref()
                    .is_some_and(|f| f.station(w.a).is_some() && f.station(w.b).is_some())
            })
        }) {
            return b.bild;
        }
        w.and_then(|w| b.loch.and_then(|k| w.oeffnungen.get(k)))
            .and_then(|o| aus_text(&o.quelle))
            .or_else(|| w.and_then(|w| aus_text(&w.quelle)))
            .or_else(|| {
                m.bildbezuege
                    .iter()
                    .find(|q| q.ebene == b.ebene)
                    .map(|q| q.bild)
            })
            .or_else(|| m.ebenen.get(b.ebene).and_then(|e| aus_text(&e.quelle)))
            .or_else(|| {
                m.waende
                    .iter()
                    .filter(|w| w.ebene == b.ebene)
                    .find_map(|w| aus_text(&w.quelle))
            })
            .unwrap_or(1)
    }
    pub fn anzeigen(&mut self, b: &mut Blatt, m: &Modell) {
        self.wechsel(Self::nummer(b, m));
        self.ebene = b.ebene;
        self.aktiv = true;
        self.durchlicht = false;
        self.messen = false;
        self.opazitaet = 0.58;
        b.fit();
    }
    pub fn zu(&mut self, b: &mut Blatt) {
        self.aktiv = false;
        self.ablesung = None;
        self.durchlicht = false;
        self.laden = None;
        self.quelle = None;
        self.bild = None;
        self.uv = None;
        b.fit();
    }
    pub fn merken(&mut self, pfade: &[PathBuf]) {
        for p in pfade {
            if !self.pfade.contains(p) {
                self.pfade.push(p.clone());
            }
        }
    }
    pub(super) fn film(
        &self,
        q: &crate::atelier::begehung::Quelle,
        stand: Option<&Path>,
        a: f64,
        b: f64,
    ) -> Result<(), String> {
        if q.weg == "foto"
            || !a.is_finite()
            || !b.is_finite()
            || a < 0.
            || b < a
            || a < q.von - 0.05
            || b > q.bis + 0.05
        {
            return Err("Zeitmarke nicht verfügbar.".into());
        }
        let mut orte = self.pfade.clone();
        if let Some(root) = &self.ordner {
            orte.push(root.join(&q.name));
        }
        if let Some(root) = stand.and_then(Path::parent) {
            orte.push(root.join("Belege").join(&q.name));
        }
        let p = orte
            .into_iter()
            .find(|p| {
                p.file_name().is_some_and(|s| s == q.name.as_str())
                    && agentenlauf::video(p)
                    && std::fs::symlink_metadata(p).is_ok_and(|s| s.is_file())
                    && agentenlauf::hash(p, &AtomicBool::new(false)).is_ok_and(|h| h == q.sha)
            })
            .ok_or_else(|| {
                format!(
                    "{} fehlt oder wurde geändert. Über Original den Belegordner neu zuordnen.",
                    q.name
                )
            })?;
        let p = p.canonicalize().map_err(|e| e.to_string())?;
        let t = (a - 0.45).max(q.von);
        let dauer = (b + 0.55).min(q.bis) - t;
        let mut cmd = std::process::Command::new("ffplay");
        cmd.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-autoexit",
            "-protocol_whitelist",
            "file",
            "-window_title",
            "KIONOV.survey · Beleg",
            "-x",
            "768",
            "-y",
            "600",
            "-ss",
        ])
        .arg(format!("{t:.4}"))
        .arg("-t")
        .arg(format!("{:.4}", dauer.max(0.1)))
        .arg("-i")
        .arg(&p)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut player = cmd
            .spawn()
            .map_err(|e| format!("Für die Wiedergabe ffplay im Suchpfad bereitstellen. {e}"))?;
        std::thread::spawn(move || {
            let _ = player.wait();
        });
        Ok(())
    }
    pub fn anhaenge(&self, m: &Modell, stand: Option<&Path>) -> Result<Vec<PathBuf>, String> {
        let mut pfade = Vec::new();
        let mut gesehen = std::collections::BTreeSet::new();
        let stop = AtomicBool::new(false);
        for b in bildfolge(&m.quellen) {
            if !gesehen.insert(b.sha.clone()) {
                continue;
            }
            let mut wege = self
                .pfade
                .iter()
                .filter(|p| p.file_name().is_some_and(|s| s == b.name.as_str()))
                .cloned()
                .collect::<Vec<_>>();
            if let Some(dir) = &self.ordner {
                wege.push(dir.join(&b.name));
            }
            if let Some(dir) = stand.and_then(Path::parent) {
                let quelle = dir.join("Belege");
                if std::fs::symlink_metadata(&quelle).is_ok_and(|s| s.is_dir()) {
                    wege.push(quelle.join(&b.name));
                }
            }
            let p=wege.into_iter().find(|p|std::fs::symlink_metadata(p).is_ok_and(|s|s.is_file())
                    &&agentenlauf::hash(p,&stop).is_ok_and(|h|h==b.sha))
                .ok_or_else(||format!("{} · Original nicht gefunden oder verändert. Über „Original“ den Ordner neu wählen.",b.name))?;
            pfade.push(p);
        }
        if pfade.is_empty() {
            return Err("Keine auflösbaren Originale vorhanden.".into());
        }
        Ok(pfade)
    }
    pub fn blatt(&mut self, b: &mut Blatt, m: &mut Modell) -> Result<(), String> {
        let Some(p) = rfd::FileDialog::new()
            .add_filter(
                crate::sprache::t("Grundrissfoto"),
                &["jpeg", "jpg", "png", "heic", "heif"],
            )
            .pick_file()
        else {
            return Ok(());
        };
        if std::fs::metadata(&p).map_err(|e| e.to_string())?.len() > 40_000_000 {
            return Err("Bild ist größer als 40 MB.".into());
        }
        let hash = agentenlauf::hash(&p, &AtomicBool::new(false))?;
        let name = p
            .file_name()
            .and_then(|v| v.to_str())
            .ok_or("Dateiname ungültig.")?;
        let zeile = format!("{name} · SHA256 {hash}");
        if !m.quellen.contains(&zeile) {
            m.quellen.push(zeile);
        }
        self.nummer = bildfolge(&m.quellen)
            .iter()
            .position(|q| q.sha == hash && q.name == name)
            .ok_or("Quelle ungültig.")?
            + 1;
        self.merken(&[p]);
        self.ordner = None;
        self.wechsel(self.nummer);
        self.aktiv = true;
        self.ebene = b.ebene;
        self.opazitaet = 0.58;
        self.durchlicht = false;
        self.messen = true;
        b.sicht = Sicht::Grundriss;
        b.fit();
        Ok(())
    }
    fn laden(&mut self, b: &Aufnahme, datei: Option<&Path>, c: &Context) {
        if self.quelle.as_ref() != Some(b) {
            // Beim ersten Laden ist die Auswahl schon vorbereitet. Ein zweiter
            // Wechsel würde die Überlagerung aus der Vorschlagskarte löschen.
            if self.quelle.is_some() {
                self.wechsel(self.nummer);
            }
            self.quelle = Some(b.clone());
            let mut wege = Vec::new();
            if let Some(dir) = self.ordner.as_ref() {
                wege.push(dir.join(&b.name));
            }
            wege.extend(
                self.pfade
                    .iter()
                    .filter(|p| p.file_name().is_some_and(|s| s == b.name.as_str()))
                    .rev()
                    .cloned(),
            );
            if let Some(dir) = datei.and_then(Path::parent) {
                let belege = dir.join("Belege");
                if std::fs::symlink_metadata(&belege).is_ok_and(|s| s.is_dir()) {
                    wege.push(belege.join(&b.name));
                }
            }
            let (tx, rx) = mpsc::channel();
            let stop = Arc::new(AtomicBool::new(false));
            self.laden = Some(Laden {
                rx,
                stop: stop.clone(),
            });
            let b = b.clone();
            let ctx = c.clone();
            std::thread::spawn(move || {
                let mut ergebnis=Err("Originale über „Ordner wählen“ zuordnen oder neben dem Projekt in den Ordner Belege legen.".into());
                for p in wege {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    if p.is_file() {
                        ergebnis = agentenlauf::belegbild(&p, &b, &stop);
                        if ergebnis.is_ok() {
                            break;
                        }
                    }
                }
                let _ = tx.send(ergebnis);
                ctx.request_repaint();
            });
        }
        let Some(job) = self.laden.as_ref() else {
            return;
        };
        match job.rx.try_recv() {
            Ok(Ok(img)) => {
                self.bild = Some(c.load_texture("survey-beleg", img, TextureOptions::LINEAR))
            }
            Ok(Err(e)) => self.fehler = e,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.fehler = "Beim Lesen der Aufnahme ist ein Fehler aufgetreten.".into()
            }
            Err(mpsc::TryRecvError::Empty) => {
                c.request_repaint_after(std::time::Duration::from_millis(300));
                return;
            }
        }
        self.laden = None;
    }
    fn punkt(&mut self, ui: &mut Ui, m: &mut Modell, ix: Option<usize>, blatt: &Blatt) {
        let Some(uv) = self.uv else { return };
        let senkrecht = self.achse.is_some();
        if let (Some(a), Some(w)) = (&self.achse, blatt.objekt(m)) {
            if let Some(o) = blatt.loch.and_then(|i| w.oeffnungen.get(i)) {
                if let (Some(mut u), Some(mut v), Some(z), Some(br), Some(h)) = (
                    a.station(w.punkt(o.ab)),
                    a.station(w.punkt(o.ab + o.breite)),
                    m.wandfuss(w).map(|z| z - m.dz(&a.staffel)),
                    o.bruestung,
                    o.hoehe,
                ) {
                    if u > v {
                        std::mem::swap(&mut u, &mut v);
                    }
                    ui.menu_button(crate::sprache::satz!("Ecke von {} verwenden", o.id), |ui| {
                        for (name, s, k) in [
                            ("links oben", u, h),
                            ("rechts oben", v, h),
                            ("rechts unten", v, 0.),
                            ("links unten", u, 0.),
                        ] {
                            if ui.button(name).clicked() {
                                self.x = s.to_string();
                                self.y = (z + br + k).to_string();
                                ui.close_menu();
                            }
                        }
                    });
                }
            }
        }
        let coord = |s: &str| {
            s.trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && v.abs() < 100000.)
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(txt(format!(
                "{} · {}",
                if self.korrektur.is_some() {
                    "Punkt ändern"
                } else {
                    "Neuer Punkt"
                },
                m.einheit
            )));
            for (name, t) in [
                (if senkrecht { "Station" } else { "X" }, &mut self.x),
                (if senkrecht { "Z" } else { "Y" }, &mut self.y),
            ] {
                ui.label(txt(name));
                ui.add(TextEdit::singleline(t).desired_width(67.).char_limit(16));
            }
            ui.checkbox(&mut self.kontrolle, crate::sprache::t("Kontrolle"));
            let pos = coord(&self.x).zip(coord(&self.y));
            if ui
                .add_enabled(pos.is_some(), Button::new(crate::sprache::t("Eintragen")))
                .clicked()
            {
                if let Some((x, y)) = pos {
                    let punkt = Passpunkt {
                        uv,
                        xy: [x, if senkrecht { -y } else { y }],
                        kontrolle: self.kontrolle,
                    };
                    let mut bezug = ix.map(|k| m.bildbezuege[k].clone()).unwrap_or(Bildbezug {
                        bild: self.nummer,
                        ebene: self.ebene,
                        punkte: vec![],
                        fassade: self.achse.clone(),
                    });
                    if let Some(j) = self.korrektur.filter(|j| *j < bezug.punkte.len()) {
                        bezug.punkte[j] = punkt;
                    } else {
                        bezug.punkte.push(punkt);
                    }
                    if let Err(e) = bezug.pruefen(m.ebenen.len(), bildfolge(&m.quellen).len()) {
                        self.fehler = e;
                    } else {
                        if let Some(k) = ix {
                            m.bildbezuege[k] = bezug;
                        } else {
                            m.bildbezuege.push(bezug);
                        }
                        self.uv = None;
                        self.korrektur = None;
                        self.fehler.clear();
                        self.x.clear();
                        self.y.clear();
                    }
                }
            }
            if ui.button(crate::sprache::t("Abbrechen")).clicked() {
                self.uv = None;
                self.korrektur = None;
                self.fehler.clear();
            }
        });
    }
    fn liste(&mut self, ui: &mut Ui, m: &mut Modell, k: usize, edit: bool) {
        let bezug = &mut m.bildbezuege[k];
        let erg = bezug.berechnen();
        let mut weg = None;
        ScrollArea::vertical()
            .id_salt("passpunkte")
            .max_height(105.)
            .show(ui, |ui| {
                for (j, p) in bezug.punkte.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        let y = if bezug.fassade.is_some() {
                            -p.xy[1]
                        } else {
                            p.xy[1]
                        };
                        let name = format!(
                            "{}{}   {:.3} / {:.3}",
                            if p.kontrolle { "K" } else { "P" },
                            j + 1,
                            p.xy[0],
                            y
                        );
                        if ui
                            .add_enabled(edit, Button::new(txt(name)))
                            .on_hover_text(crate::sprache::t("Koordinaten oder Zuordnung ändern"))
                            .clicked()
                        {
                            self.korrektur = Some(j);
                            self.uv = Some(p.uv);
                            self.x = p.xy[0].to_string();
                            self.y = y.to_string();
                            self.kontrolle = p.kontrolle;
                        }
                        if let Ok(e) = &erg {
                            ui.label(
                                txt(format!("Δ {:.3} {}", e.rest[j], m.einheit))
                                    .color(if p.kontrolle { WARNUNG } else { SUB }),
                            );
                        }
                        if edit
                            && ui
                                .small_button("×")
                                .on_hover_text(crate::sprache::t("Punkt entfernen"))
                                .clicked()
                        {
                            weg = Some(j);
                        }
                    });
                }
            });
        if let Some(j) = weg {
            bezug.punkte.remove(j);
            self.uv = None;
            self.korrektur = None;
            if bezug.punkte.is_empty() {
                m.bildbezuege.remove(k);
            }
        }
    }
    fn original(
        &mut self,
        ui: &mut Ui,
        bez: Option<&Bildbezug>,
        darf_messen: bool,
        modell: &Modell,
        blatt: &mut Blatt,
    ) {
        let Some(tex) = self.bild.as_ref() else {
            return;
        };
        let (r, res) = ui.allocate_exact_size(
            ui.available_size().max(vec2(40., 40.)),
            Sense::click_and_drag(),
        );
        let p = ui.painter_at(r);
        p.rect_filled(r, 0, PAPER);
        let size = tex.size_vec2();
        let fit = (r.width() / size.x).min(r.height() / size.y);
        if let Some(a) = self.lupe.take() {
            if let Some((zoom, pan)) = a.ansicht(size, r.size()) {
                self.zoom = zoom;
                self.pan = pan;
                self.fehler.clear();
            } else {
                self.fehler =
                    "Die Pixelmaße der Lupe stimmen nicht mit dem geladenen Original überein."
                        .into();
            }
        }
        if res.dragged() {
            self.pan += res.drag_delta();
        }
        if let Some(cursor) = res.hover_pos() {
            let alt = self.zoom;
            self.zoom = (self.zoom * (ui.input(|i| i.smooth_scroll_delta.y) * 0.004).exp())
                .clamp(0.35, 40.);
            self.pan += (cursor - r.center() - self.pan) * (1. - self.zoom / alt);
        }
        let area = Rect::from_center_size(r.center() + self.pan, size * fit * self.zoom);
        p.image(
            tex.id(),
            area,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            WHITE,
        );
        if darf_messen {
            if let Some(a) = res
                .interact_pointer_pos()
                .filter(|q| res.clicked() && area.contains(*q))
            {
                let v = (a - area.min) / area.size();
                self.uv = Some([v.x as f64, v.y as f64]);
            }
        }
        let at = |[x, y]: Punkt| area.min + vec2(x as f32, y as f32) * area.size();
        if let Some(ab) = &mut self.ablesung {
            if let Some(a) = res
                .interact_pointer_pos()
                .filter(|q| res.clicked() && area.contains(*q))
            {
                let v = (a - area.min) / area.size();
                ab.punkt([v.x as f64, v.y as f64]);
            }
            ab.anzeigen(
                &p.with_clip_rect(area.intersect(r)),
                &at,
                res.hover_pos().filter(|q| area.contains(*q)),
            );
            res.on_hover_cursor(CursorIcon::Crosshair);
            return;
        }
        if !darf_messen && (self.kamera.netz || self.kamera.punkte) {
            if let Some((_, bild)) = modell.kamerabild(self.nummer) {
                let click = res
                    .interact_pointer_pos()
                    .filter(|q| res.clicked() && area.contains(*q));
                self.kamera.malen(
                    &p.with_clip_rect(area.intersect(r)),
                    bild,
                    modell,
                    blatt,
                    &at,
                    click,
                );
            }
        }
        if let Some(b) = bez.filter(|_| !self.kamera.netz || darf_messen) {
            if let (Some(a), Ok(fit)) = (&b.fassade, b.berechnen()) {
                if self.durchlicht || darf_messen {
                    let cursor = res
                        .interact_pointer_pos()
                        .filter(|q| res.clicked() && area.contains(*q) && !darf_messen);
                    let hit = fassadennetz(
                        &p.with_clip_rect(area.intersect(r)),
                        a,
                        &fit,
                        modell,
                        blatt,
                        &at,
                        cursor,
                    );
                    if let Some((ix, j)) = hit {
                        blatt.wahl(Some(ix), Some(j));
                        blatt.eigenschaften = true;
                    }
                }
            }
            for (i, q) in b.punkte.iter().enumerate() {
                let o = at(q.uv);
                let col = if q.kontrolle { WARNUNG } else { TEAL };
                p.circle(o, 4., col, (1.5, WHITE));
                let l = o + vec2(0., -13.);
                p.rect_filled(Rect::from_center_size(l, vec2(25., 14.)), 3, WHITE);
                p.text(
                    l,
                    Align2::CENTER_CENTER,
                    format!("{}{}", if q.kontrolle { "K" } else { "P" }, i + 1),
                    sem(10.),
                    col,
                );
            }
        }
        if let Some(pt) = self.uv.filter(|_| darf_messen) {
            let o = at(pt);
            p.circle_stroke(o, 6., (1.7, RED));
            for d in [Vec2::X, Vec2::Y] {
                p.line_segment([o - 8. * d, o + 8. * d], (1., RED));
            }
        }
    }
    pub fn flaeche(
        &mut self,
        ui: &mut Ui,
        b: &mut Blatt,
        m: &mut Modell,
        edit: bool,
        datei: Option<&Path>,
    ) {
        b.unterlage = None;
        if !self.aktiv {
            b.show(ui, m, edit);
            return;
        }
        let folge = bildfolge(&m.quellen);
        if folge.is_empty() {
            self.zu(b);
            b.show(ui, m, edit);
            return;
        }
        if self.ebene != b.ebene {
            self.ebene = b.ebene;
            self.wechsel(Self::nummer(b, m));
        }
        self.nummer = self.nummer.clamp(1, folge.len());
        let mut idx = self.nummer;
        let mut ende = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(idx > 1, Button::new("<"))
                .on_hover_text(crate::sprache::t("Vorige Aufnahme"))
                .clicked()
            {
                idx -= 1;
            }
            ui.menu_button(
                crate::sprache::satz!("Bild {idx} / {}", folge.len()),
                |ui| {
                    ScrollArea::vertical().max_height(360.).show(ui, |ui| {
                        for (i, t) in folge.iter().enumerate() {
                            let name = t.zeit.as_ref().unwrap_or(&t.name);
                            if ui
                                .selectable_label(idx == i + 1, format!("#{} · {name}", i + 1))
                                .clicked()
                            {
                                idx = i + 1;
                                ui.close_menu();
                            }
                        }
                    });
                },
            );
            if ui
                .add_enabled(idx < folge.len(), Button::new(">"))
                .on_hover_text(crate::sprache::t("Nächste Aufnahme"))
                .clicked()
            {
                idx += 1;
            }
            if ui.button(crate::sprache::t("Zur Auswahl")).clicked() {
                idx = Self::nummer(b, m).clamp(1, folge.len());
            }
            if ui.button(crate::sprache::t("Einpassen")).clicked() {
                self.zoom = 1.;
                self.pan = Vec2::ZERO;
                b.fit();
            }
            if ui.button(crate::sprache::t("Ordner wählen")).clicked() {
                if let Some(d) = rfd::FileDialog::new().pick_folder() {
                    self.ordner = Some(d);
                    self.wechsel(idx);
                }
            }
            if ui
                .button("×")
                .on_hover_text(crate::sprache::t("Bildvergleich schließen"))
                .clicked()
            {
                ende = true;
            }
        });
        if ende {
            self.zu(b);
            b.show(ui, m, edit);
            return;
        }
        if self.ablesung.is_none()
            && !self.messen
            && !self.durchlicht
            && self.bild.is_some()
            && self.nummer == idx
        {
            lupe::zeile(ui, m, b, &mut idx, &folge, &mut self.lupe);
        }
        if self.nummer != idx {
            self.wechsel(idx);
        }
        if self.ablesung.is_none() {
            self.kamera
                .leiste(ui, m, idx, &mut self.messen, &mut self.durchlicht);
        }
        let orig = &folge[idx - 1];
        self.laden(orig, datei, ui.ctx());
        let name = orig
            .zeit
            .as_ref()
            .map_or_else(|| orig.name.clone(), |t| format!("{t} · {}", orig.name));
        let ebene = b.ebene;
        let ix = |m: &Modell| {
            m.bildbezuege
                .iter()
                .position(|v| v.ebene == ebene && v.bild == idx)
                .or_else(|| {
                    m.bildbezuege
                        .iter()
                        .position(|v| v.fassade.is_some() && v.bild == idx)
                })
        };
        if let Some(k) = ix(m) {
            self.achse = m.bildbezuege[k].fassade.clone();
        }
        let wert = ix(m).map(|k| m.bildbezuege[k].berechnen());
        let fit = wert.as_ref().and_then(|v| v.as_ref().ok());
        if fit.is_none() || !edit {
            self.ablesung = None;
        }
        ui.horizontal_wrapped(|ui| {
            if self.bild.is_some() {
                if edit && ix(m).is_none() {
                    if let Some(w) = b.objekt(m) {
                        if ui
                            .selectable_label(
                                self.achse.is_some(),
                                crate::sprache::satz!("Fassade {}", w.id),
                            )
                            .clicked()
                        {
                            self.achse = Some(Fassade {
                                staffel: w.staffel.clone(),
                                a: w.a,
                                b: w.b,
                                bezug: w.id.clone(),
                            });
                            self.messen = true;
                        }
                    }
                    if self.achse.is_some()
                        && ui.button(crate::sprache::t("Achse wenden")).clicked()
                    {
                        let f = self.achse.as_mut().unwrap();
                        std::mem::swap(&mut f.a, &mut f.b);
                    }
                    if self.achse.is_some()
                        && orig.zeit.is_none()
                        && ui.button(crate::sprache::t("Grundriss")).clicked()
                    {
                        self.achse = None;
                    }
                }
                if edit
                    && (orig.zeit.is_none() || self.achse.is_some())
                    && ui
                        .toggle_value(&mut self.messen, crate::sprache::t("Passpunkte"))
                        .clicked()
                {
                    self.ablesung = None;
                    self.durchlicht = false;
                    self.kamera.netz = false;
                }
                if edit && fit.is_some() {
                    let erlaubt = m.einheit == "m" && b.objekt(m).is_some();
                    if ui
                        .add_enabled(
                            erlaubt || self.ablesung.is_some(),
                            Button::new(crate::sprache::t("Bildmaß"))
                                .selected(self.ablesung.is_some()),
                        )
                        .on_disabled_hover_text(crate::sprache::t(
                            "In einem metrischen Entwurf zuerst die Wand oder Öffnung wählen.",
                        ))
                        .on_hover_text(crate::sprache::t(
                            "Eine Strecke am Original ablesen und mit den Messungen vergleichen.",
                        ))
                        .clicked()
                    {
                        if self.ablesung.is_some() {
                            self.ablesung = None;
                        } else {
                            self.messen = false;
                            self.durchlicht = false;
                            self.kamera = Default::default();
                            self.ablesung = Some(Default::default());
                        }
                    }
                }
                if fit.is_some()
                    && ui
                        .toggle_value(&mut self.durchlicht, crate::sprache::t("Überlagern"))
                        .clicked()
                {
                    self.ablesung = None;
                    self.messen = false;
                    self.kamera.netz = false;
                    if self.achse.is_none() {
                        b.sicht = Sicht::Grundriss;
                    }
                    b.fit();
                }
            }
            if self.laden.is_some() {
                ui.spinner();
            }
            ui.add(Label::new(txt(&name)).truncate())
                .on_hover_text(format!("{name}\nSHA256 {}", orig.sha));
        });
        if !self.fehler.is_empty() {
            ui.label(txt(&self.fehler).color(RED));
        }
        if let Some(erg) = &wert {
            match erg {
                Ok(q) => {
                    let check = q.max_kontrolle.map_or_else(
                        || "unabhängige Kontrolle offen".into(),
                        |v| format!("Kontrolle max. {v:.3} {}", m.einheit),
                    );
                    ui.label(txt(crate::sprache::satz!(
                        "Einpassung RMS {:.3} {} · {check}",
                        q.rms,
                        m.einheit
                    )));
                }
                Err(s) => {
                    ui.label(txt(s).color(WARNUNG));
                }
            }
        }
        if let Some(f) = &self.achse {
            ui.label(txt(crate::sprache::satz!("Fassadenebene {} · Öffnungen in derselben Flucht. Bezug A ({:.2} / {:.2}) bis B ({:.2} / {:.2}).",f.bezug,f.a[0],f.a[1],f.b[0],f.b[1])));
        }
        if let (Some(a), Some(k), Some(_)) = (&mut self.ablesung, ix(m), self.bild.as_ref()) {
            let blatt = m.bildbezuege[k].clone();
            if a.zeile(ui, m, b, &blatt, &mut self.messziel) {
                self.ablesung = None;
            }
        }
        let darf = self.messen
            && edit
            && (orig.zeit.is_none() || self.achse.is_some())
            && self.bild.is_some();
        if darf {
            if self.uv.is_none() {
                ui.label(txt(if self.achse.is_some(){crate::sprache::t("Bildpunkt wählen. Station ab A und absolute Höhe Z oder eine Ecke der markierten Öffnung zuweisen.")}else{crate::sprache::t("Auf dem Original einen Eckpunkt anklicken, dann X und Y der Zeichenebene eingeben. Kontrollpunkte werden nur geprüft.")}));
            }
            self.punkt(ui, m, ix(m), b);
            if let Some(k) = ix(m) {
                self.liste(ui, m, k, edit);
            }
        }
        if let (Some(fit), Some(tex)) = (
            fit,
            self.bild
                .as_ref()
                .filter(|_| self.durchlicht && b.sicht == Sicht::Grundriss && self.achse.is_none()),
        ) {
            ui.add(Slider::new(&mut self.opazitaet, 0.1..=1.).text("Deckkraft"));
            b.unterlage = Some(Unterlage {
                tex: tex.clone(),
                fit: fit.clone(),
                staerke: self.opazitaet,
            });
            b.show(ui, m, edit);
            return;
        }
        let bez = ix(m).map(|k| m.bildbezuege[k].clone());
        let breit = ui.available_width();
        if breit < 520. || darf || self.ablesung.is_some() || self.kamera.gross() {
            self.original(ui, bez.as_ref(), darf, m, b);
        } else {
            let h = ui.available_height();
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(breit * 0.48, h),
                    Layout::top_down(Align::Min),
                    |ui| self.original(ui, bez.as_ref(), darf, m, b),
                );
                ui.separator();
                ui.allocate_ui_with_layout(
                    ui.available_size(),
                    Layout::top_down(Align::Min),
                    |ui| b.show(ui, m, edit),
                );
            });
        }
    }
}
