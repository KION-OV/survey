//! Einheitlicher Desktopstart der Modellansicht, ohne erneutes Lesen von
//! Dateien oder wiederholte Ausführung von Startaufträgen.
//! SPDX-License-Identifier: AGPL-3.0-only
use eframe::{AppCreator, Error, NativeOptions, Renderer};
use std::cell::RefCell;
use std::rc::Rc;

/// Nutzt dieselbe Tiefenauflösung wie PLAN. Falls bereits die Einrichtung
/// von WGPU scheitert, bleibt der einmalige App-Konstruktor für Glow erhalten.
/// Nach Übergabe an die Anwendung werden Fehler immer zurückgegeben.
pub fn starten(
    name: &str,
    mut optionen: NativeOptions,
    cpu: bool,
    anwendung: AppCreator<'static>,
) -> eframe::Result {
    let auftrag = Rc::new(RefCell::new(Some(anwendung)));
    let starten = |optionen: NativeOptions| {
        let start = auftrag.clone();
        eframe::run_native(
            name,
            optionen,
            Box::new(move |cc| {
                super::gpu::gpu_init(cc);
                let f = start
                    .borrow_mut()
                    .take()
                    .ok_or("Das Programm wurde bereits gestartet.")?;
                f(cc)
            }),
        )
    };
    optionen.multisampling = 0;
    optionen.stencil_buffer = 0;
    if !cpu {
        optionen.depth_buffer = 32;
        optionen.renderer = Renderer::Wgpu;
        match starten(optionen.clone()) {
            Err(Error::Wgpu(e)) if auftrag.borrow().is_some() && optionen.run_and_return => {
                eprintln!("KIONOV 3D · WGPU nicht verfügbar. CPU-Darstellung wird gestartet. {e}");
            }
            result => return result,
        }
    }
    optionen.depth_buffer = 0;
    optionen.renderer = Renderer::Glow;
    starten(optionen)
}
