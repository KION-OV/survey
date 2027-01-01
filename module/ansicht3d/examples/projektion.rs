//! Vom Weltpunkt zum Pixel und zurück, ohne ein Bild zu allozieren.
//! SPDX-License-Identifier: AGPL-3.0-only
use kionov_ansicht3d::{welt, Camera};

fn main() {
    let ursprung = [900_000., 5_000_000., 100.];
    let punkt = [900_000.012, 5_000_000.5, 102.];
    let lokal = welt(punkt, ursprung);
    let cam = Camera::new(&[], 0., 0., 800, 600);
    let pixel = cam.screen(lokal);
    let ort = cam.schnitt(pixel, 1, punkt[1], ursprung).unwrap();
    assert!(punkt
        .into_iter()
        .zip(ort)
        .all(|(a, b)| (a - b).abs() < 1e-6));
    println!("Pixel {pixel:?} · Weltpunkt {ort:?} m");
}
