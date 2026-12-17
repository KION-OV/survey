//! Eigenständiger Einstieg. Kein lokaler PLAN-Checkout und kein Server erforderlich.
mod ansicht;
mod anzeige;
mod app;
mod auswertung;
mod design;
mod entwurf;
mod fach;
mod kplan;
mod pilot;
mod plan;
mod planauftrag;
mod profil;
mod spatial;

use eframe::egui;
use std::{path::PathBuf, sync::atomic::AtomicBool};
fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let mut pfad = None;
    let mut pruefen = false;
    let mut grat = false;
    let mut bild = None;
    let mut size = [1440., 900.];
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--check") => pruefen = true,
            Some("--grat") => grat = true,
            Some("--capture") => {
                bild = Some(PathBuf::from(
                    args.next().ok_or("Dateiname für Sichtprobe fehlt.")?,
                ))
            }
            Some("--size") => {
                let size_arg = args.next().ok_or("Fenstergröße fehlt.")?;
                let (w, h) = size_arg
                    .to_str()
                    .and_then(|s| s.split_once('x'))
                    .ok_or("Erwartet wird Breite x Höhe.")?;
                let w: u32 = w.parse().map_err(|_| "Breite ungültig.")?;
                let h: u32 = h.parse().map_err(|_| "Höhe ungültig.")?;
                if !(720..=4096).contains(&w) || !(620..=2400).contains(&h) {
                    return Err("Unterstützte Größe 720×620 bis 4096×2400.".into());
                }
                size = [w as f32, h as f32]
            }
            Some("--help" | "-h") => {
                println!("{} [Projekt.kplan] [--check] [--grat] [--size 1440x900] [--capture Ausgabe.png]",profil::NAME);
                return Ok(());
            }
            _ if pfad.is_none()
                && PathBuf::from(&a)
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("kplan")) =>
            {
                pfad = Some(PathBuf::from(a))
            }
            _ => return Err("Unbekannter Parameter. --help zeigt die Optionen.".into()),
        }
    }
    let quelle = if let Some(datei) = pfad {
        plan::Plan::oeffnen(&datei, &AtomicBool::new(false))?
    } else {
        plan::Plan::beispiel()
    };
    if pruefen {
        let d = fach::Fach::default();
        if !d.gueltig() || !d.vorschlag().gueltig() {
            return Err("Fachbeispiel ungültig.".into());
        }
        println!(
            "{}",
            serde_json::json!({"module":profil::ID,"plan":quelle.bezug,"levels":quelle.ebenen.len(),"objects":quelle.teile.len(),
            "summary":(!quelle.bezug.beispiel).then(||serde_json::json!({"columns":auswertung::SPALTEN,"levels":auswertung::gruppieren(&quelle),"elevationsM":quelle.hoehen.geschosse.iter().map(|g|g.z).collect::<Vec<_>>(),"stairOpenings":quelle.hoehen.geschosse.iter().map(|g|g.holes.len()).collect::<Vec<_>>(),"levelIssue":quelle.hoehen.zuordnung})),"hint":fach::pruefe(&quelle),"preview":quelle.bezug.beispiel.then(||d.empfehlung())})
        );
        return Ok(());
    }
    let capture = bild.is_some();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size([720., 620.])
        .with_icon(
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/KIONOV-128.png"))
                .map_err(|e| e.to_string())?,
        );
    if capture {
        viewport = viewport
            .with_active(false)
            .with_position([-8192., 0.])
            .with_taskbar(false)
            .with_decorations(false)
    }
    let config = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport,
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        profil::NAME,
        config,
        Box::new(move |cc| {
            if capture {
                cc.egui_ctx.set_pixels_per_point(1.)
            }
            Ok(Box::new(app::App::neu(&cc.egui_ctx, quelle, grat, bild)))
        }),
    )
    .map_err(|e| e.to_string())
}
