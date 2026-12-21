//! Zweistufige Bildprüfung. Der KI-Agent kann nur Ausschnitte schon ausgewählter
//! Originale anfordern. Modellbilder, Dateien und Netzadressen sind keine
//! gültigen Ziele. Größe und Bildzahl sind pro Durchlauf begrenzt.
use super::{dekodieren, AtomicBool, Ordering, Path, PathBuf, Value};
use image::{imageops, Rgb, RgbImage};
use serde::Deserialize;

pub(super) const AUFTRAG: &str = r#"Vorprüfung mit der Bildlupe. Löse den Auftrag erst im nächsten Schritt. Wähle jetzt selbst die entscheidenden Details auf den in bildfolge tatsächlich beigefügten Originalbildern. Wo vorhanden, verschiedene Perspektiven, offene oder widersprüchliche Stellen, Übergänge und Unterkanten bevorzugen. Wähle den Ausschnitt mit etwas Kontext, sodass Verdeckungen und Bauteilgrenzen überprüfbar sind. Weder Kontrollansichten noch historische, nicht angehängte Belege als Original verwenden. Noch KEINE Geometrie, Änderungen oder Werkzeuge außer dieser Auswahl. Antworte nur {"lupe":[{"bild":Bildnummer nach #,"uv":[links,oben,rechts,unten],"ziel":"konkrete Frage und ggf. Objekt-IDs"}]}. Bildkoordinaten als Bruchteil des Originalbildes zwischen 0 und 1, Ursprung links oben. Höchstens 16 verschiedene Ausschnitte. Ohne sinnvolles Ziel leere Liste."#;

pub(super) const ANLEITUNG: &str = r#"Die Bildlupe ist abgeschlossen. Bearbeite nun den eigentlichen Auftrag. Die mit Lupe bezeichneten Tafeln stammen direkt aus den nummerierten Originalen, mit demselben Ausschnitt links in Originalfarben und rechts mit gedehntem Helligkeitskontrast. Die Marken außerhalb haben je 10 Prozent Abstand. Ein Bildausschnitt ist niemals ein zweiter unabhängiger Beleg. Die Zielfragen sind zu überprüfende Vermutungen. Gegenprüfung am vollständigen Original und an unterschiedlichen Blickrichtungen erforderlich. Fehlende Bildinformation lässt sich nicht durch Vergrößerung ersetzen."#;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ausschnitt {
    bild: usize,
    uv: [f64; 4],
    ziel: String,
}
fn grenzen([l, o, r, u]: [f64; 4], w: u32, h: u32) -> Result<[u32; 4], String> {
    let links = (l * w as f64).floor() as u32;
    let oben = (o * h as f64).floor() as u32;
    let rechts = (r * w as f64).ceil() as u32;
    let unten = (u * h as f64).ceil() as u32;
    if [l, o, r, u].iter().any(|v| !(0.0..=1.0).contains(v))
        || rechts.saturating_sub(links) < 8
        || unten.saturating_sub(oben) < 8
    {
        return Err("Bildlupe · Den Bereich innerhalb des Originals mit mindestens acht Pixeln je Richtung wählen.".into());
    }
    Ok([links, oben, rechts - links, unten - oben])
}
fn tafel(original: &RgbImage, [x, y, w, h]: [u32; 4]) -> RgbImage {
    let ausschnitt = imageops::crop_imm(original, x, y, w, h);
    let s = (910. / f64::from(w)).min(1080. / f64::from(h)).min(5.);
    let (a, b) = (
        (f64::from(w) * s).round().max(1.) as u32,
        (f64::from(h) * s).round().max(1.) as u32,
    );
    let rgb = imageops::resize(&*ausschnitt, a, b, imageops::FilterType::Triangle);
    let grau = |p: &Rgb<u8>| (54 * p[0] as usize + 183 * p[1] as usize + 19 * p[2] as usize) / 256;
    let mut hist = [0u32; 256];
    for p in rgb.pixels() {
        hist[grau(p)] += 1;
    }
    let grenze = |q| {
        let mut n = 0;
        hist.iter()
            .position(|v| {
                n += *v;
                n >= q
            })
            .unwrap_or(255)
    };
    let floor = grenze((a * b / 100).max(1));
    let oben = grenze(a * b - a * b / 100);
    let mut out = RgbImage::from_pixel(2 * a + 42, b + 28, Rgb([29, 43, 56]));
    for (x, y, p) in rgb.enumerate_pixels() {
        out.put_pixel(x + 14, y + 14, *p);
        let v = grau(p);
        let ton = if oben > floor + 12 {
            255 * v.saturating_sub(floor) / (oben - floor)
        } else {
            v
        };
        out.put_pixel(x + a + 28, y + 14, Rgb([ton.min(255) as u8; 3]));
    }
    for k in 0..=10 {
        let len = if k % 5 == 0 { 10 } else { 5 };
        for j in 1..=len {
            for dx in [14, a + 28] {
                let c = Rgb([93, 221, 228]);
                out.put_pixel(dx + k * (a - 1) / 10, 14 - j, c);
                out.put_pixel(dx + k * (a - 1) / 10, b + 13 + j, c);
                out.put_pixel(dx - j, 14 + k * (b - 1) / 10, c);
                out.put_pixel(dx + a - 1 + j, 14 + k * (b - 1) / 10, c);
            }
        }
    }
    out
}
pub(super) fn anfordern(
    wahl: &Value,
    original: &[PathBuf],
    nummern: &[usize],
    ziel: &Path,
    stop: &AtomicBool,
) -> Result<Vec<(PathBuf, String)>, String> {
    let liste = serde_json::from_value::<Vec<Ausschnitt>>(wahl["lupe"].clone())
        .map_err(|e| format!("Bildlupe · Auswahl unlesbar. {e}"))?;
    if liste.len() > 16 {
        return Err("Bildlupe · Höchstens 16 Ausschnitte auswählen.".into());
    }
    let mut aus = vec![];
    let mut geladen = None;
    let mut voriges = 0;
    for (i, k) in liste.into_iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return Err("Abgebrochen.".into());
        }
        let n = nummern
            .iter()
            .position(|&b| k.bild == b)
            .and_then(|j| original.get(j))
            .ok_or_else(|| format!("Bildlupe · Bild #{} fehlt in der Auswahl.", k.bild))?;
        if k.bild == 0 || k.ziel.trim().is_empty() || k.ziel.len() > 1024 {
            return Err("Bildlupe · Fehlende Nummer oder ungeeignete Zielfrage.".into());
        }
        if voriges != k.bild {
            drop(geladen.take());
            geladen = Some(dekodieren(n)?.into_rgb8());
            voriges = k.bild;
        }
        let rgb = geladen.as_ref().ok_or("Bildlupe · Bild fehlt.")?;
        let rechteck = grenzen(k.uv, rgb.width(), rgb.height())?;
        let out = ziel.join(format!("lupe-{i}.png"));
        tafel(rgb, rechteck).save(&out).map_err(|e| e.to_string())?;
        let [x, y, w, h] = rechteck;
        aus.push((
            out,
            format!(
                "Lupe {} · Original #{} · {}×{} px · ab ({x},{y}), {w}×{h} px · {}",
                i + 1,
                k.bild,
                rgb.width(),
                rgb.height(),
                k.ziel
            ),
        ));
    }
    Ok(aus)
}
#[cfg(test)]
mod tests {
    #[test]
    fn bildauswahl_ist_keine_bauteilaenderung() {
        use super::super::json_antwort;
        let wahl = r#"{"lupe":[{"bild":1,"uv":[0.2,0.3,0.8,0.7],"ziel":"Synthetische Kante"}]}"#;
        let beides = r#"{"lupe":[],"umbau":{"hinweise":[]}}"#;
        let schritt = r#"{"antwort":"Prüfbereich","umbau":{"hinweise":[]}}"#;
        assert!(json_antwort(wahl, true).is_ok());
        assert!(json_antwort(wahl, false).is_err());
        for auswahl in [false, true] {
            assert!(json_antwort(beides, auswahl).is_err());
        }
        assert!(json_antwort(schritt, true).is_err());
        assert!(json_antwort(schritt, false).is_ok());
    }
    #[test]
    fn bereich_gegen_original_geprueft() {
        use super::*;
        assert_eq!(
            grenzen([0.1, 0., 0.9, 1.], 300, 100).unwrap(),
            [30, 0, 240, 100]
        );
        assert!(grenzen([0.3, 0., 0.32, 1.], 300, 100).is_err());
        assert!(grenzen([0., -0.1, 0.2, 0.5], 300, 100).is_err());
        let img = RgbImage::from_pixel(80, 40, Rgb([135, 105, 19]));
        let p = tafel(&img, [2, 3, 20, 25]);
        assert_eq!(p.get_pixel(16, 16), &Rgb([135, 105, 19]));
        assert_eq!(p.get_pixel(128, 17)[0], p.get_pixel(128, 17)[1]);
        let arg = serde_json::json!({"lupe":[{"bild":2,"ziel":"Prüfbereich","uv":[0.,0.,1.,1.]}]});
        assert!(
            anfordern(&arg, &[], &[1], Path::new("."), &AtomicBool::new(false))
                .unwrap_err()
                .contains("#2")
        );
    }
}
