//! Nur im optionalen Aufnahme-Build. Echte Mausereignisse an dieselbe App
//! und Bildabruf aus dem nativen Viewport, ohne Aufnahme des Desktops.
use super::*;
use std::io::Write;
use std::process::{Child, Command, Stdio};

#[derive(serde::Deserialize)]
struct Punkt {
    bild: usize,
    x: f32,
    y: f32,
    #[serde(default)]
    gedrueckt: bool,
}

pub(super) struct Aufnahme {
    punkte: Vec<Punkt>,
    nr: usize,
    gedrueckt: bool,
    warten: bool,
    vorlauf: usize,
    ziel: PathBuf,
    cmd: Command,
    ffmpeg: Option<Child>,
    eingang: [usize; 2],
}

impl App {
    pub fn produktfilm(&mut self) -> Result<(), String> {
        let Some(ziel) = self
            .capture
            .as_deref()
            .filter(|p| p.extension().is_some_and(|e| e == "mp4"))
        else {
            return Ok(());
        };
        let quelle =
            std::env::var_os("SURVEY_FILM_ABLAUF").ok_or("Datei mit Mausbewegungen fehlt.")?;
        let punkte: Vec<Punkt> =
            serde_json::from_slice(&std::fs::read(quelle).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        if ziel.exists()
            || punkte.len() < 2
            || punkte[0].bild != 0
            || punkte.last().unwrap().bild >= 1440
            || punkte.windows(2).any(|p| p[0].bild >= p[1].bild)
            || punkte
                .iter()
                .any(|p| !(0.0..1440.).contains(&p.x) || !(0.0..900.).contains(&p.y))
        {
            return Err("Freien Ausgabepfad und Bildfolge mit 1440 × 900 prüfen.".into());
        }
        let mut cmd =
            Command::new(std::env::var_os("SURVEY_FFMPEG").ok_or("Pfad zu FFmpeg fehlt.")?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        self.film = Some(Aufnahme {
            punkte,
            nr: 0,
            gedrueckt: false,
            warten: false,
            vorlauf: 6,
            ziel: ziel.to_path_buf(),
            cmd,
            ffmpeg: None,
            eingang: [0, 0],
        });
        Ok(())
    }
}

impl Aufnahme {
    pub(super) fn eingabe(&mut self, input: &mut RawInput) {
        input
            .events
            .retain(|e| matches!(e, Event::Screenshot { .. }));
        input.dropped_files.clear();
        input.hovered_files.clear();
        input.focused = true;
        input.modifiers = Modifiers::default();
        input.time = Some((self.nr + 6 - self.vorlauf) as f64 / 24.);
        input.predicted_dt = 1. / 24.;
        if self.warten {
            return;
        }
        let j = self.punkte.partition_point(|p| p.bild <= self.nr);
        let a = &self.punkte[j - 1];
        let b = self.punkte.get(j).unwrap_or(a);
        let t = (self.nr - a.bild) as f32 / (b.bild - a.bild).max(1) as f32;
        let pos = pos2(a.x, a.y).lerp(pos2(b.x, b.y), t * t * (3. - 2. * t));
        let pos = input
            .screen_rect
            .map_or(pos, |r| r.lerp_inside(vec2(pos.x / 1440., pos.y / 900.)));
        input.events.push(Event::PointerMoved(pos));
        if a.gedrueckt != self.gedrueckt {
            self.gedrueckt = a.gedrueckt;
            input.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: self.gedrueckt,
                modifiers: Modifiers::NONE,
            });
        }
    }

    pub(super) fn bild(&mut self, c: &Context) -> bool {
        c.request_repaint();
        if self.vorlauf > 0 {
            self.vorlauf -= 1;
            return false;
        }
        // Der Renderer verarbeitet die Anforderung unter Umständen erst
        // im Folgeframe. Bis zum Rückruf bleibt derselbe Zeiger sichtbar.
        Self::zeiger(c);
        if self.warten {
            let frame = c.input(|i| {
                i.events.iter().find_map(|e| match e {
                    Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(frame) = frame {
                if self.ffmpeg.is_none() {
                    let [w, h] = frame.size;
                    assert!(
                        w.abs_diff(h * 8 / 5) <= 1,
                        "Fenster im Format 16:10 verwenden"
                    );
                    self.eingang = frame.size;
                    let ffmpeg = self
                        .cmd
                        .args([
                            "-nostdin",
                            "-loglevel",
                            "error",
                            "-n",
                            "-f",
                            "rawvideo",
                            "-pix_fmt",
                            "rgba",
                            "-s",
                            &format!("{w}x{h}"),
                            "-r",
                            "24",
                            "-i",
                            "pipe:0",
                            "-an",
                            "-vf",
                            "scale=1440:900:flags=lanczos,setsar=1",
                            "-c:v",
                            "libx264",
                            "-threads",
                            "3",
                            "-crf",
                            "15",
                            "-pix_fmt",
                            "yuv420p",
                            "-movflags",
                            "+faststart",
                        ])
                        .arg(&self.ziel)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::null())
                        .spawn()
                        .expect("FFmpeg starten");
                    self.ffmpeg = Some(ffmpeg);
                }
                assert_eq!(
                    frame.size, self.eingang,
                    "Bildgröße während der Aufnahme geändert"
                );
                let ffmpeg = self.ffmpeg.as_mut().unwrap();
                let bytes: Vec<u8> = frame.pixels.iter().flat_map(|x| x.to_array()).collect();
                ffmpeg
                    .stdin
                    .as_mut()
                    .unwrap()
                    .write_all(&bytes)
                    .expect("Bild an FFmpeg");
                if self.nr == self.punkte.last().unwrap().bild {
                    drop(ffmpeg.stdin.take());
                    assert!(ffmpeg.wait().expect("FFmpeg").success());
                    return true;
                }
                self.nr += 1;
                self.warten = false;
            }
            return false;
        }
        c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        self.warten = true;
        false
    }

    fn zeiger(c: &Context) {
        // Der Windows-Zeiger liegt außerhalb des Bildpuffers. Am tatsächlichen
        // Zeigerort im Viewport die gewohnte Kontur ergänzen.
        if let Some(p) = c.pointer_latest_pos() {
            let pen = c.layer_painter(LayerId::new(Order::Tooltip, Id::new("Filmzeiger")));
            let p = |x, y| p + vec2(x, y);
            let ecken = [
                p(0., 0.),
                p(0., 19.),
                p(5., 14.),
                p(9., 22.),
                p(12., 20.5),
                p(8., 13.),
                p(15., 13.),
            ];
            for index in [[0, 1, 2, 6], [2, 3, 4, 5]] {
                pen.add(Shape::convex_polygon(
                    index.map(|k| ecken[k]).to_vec(),
                    Color32::BLACK,
                    Stroke::NONE,
                ));
            }
            pen.add(Shape::closed_line(
                ecken.to_vec(),
                Stroke::new(1.35_f32, Color32::WHITE),
            ));
        }
    }
}
