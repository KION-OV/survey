# KIONOV Ansicht 3D

`kionov-ansicht3d` 0.2.1 ist der in [KION-OV/ansicht3d](https://github.com/KION-OV/ansicht3d) gepflegte gemeinsame Viewer für native egui-Anwendungen. Der Kern liest keine Projektdateien und fordert keine Rechte an. Das Fachprogramm liefert die sichtbare Geometrie, prüft die Quelle und entscheidet, welche Aktion ein Treffer öffnen darf.

Die Kamera, die Rasterung, das WGPU-Grundgerüst und der Shader gehen auf **KIONOV.plan**, Stand `e37726a`, `Plan-Rust/src/raum.rs` und `Plan-Rust/src/raum/` zurück. Die Fassung aus **KIONOV.struct**, `module/ansicht3d`, ergänzt freie Flächen, Profile, Linien, Punkte, die Trefferprüfung und `kionov.ansicht3d/1`. Die [AGPL-3.0-Lizenz](LICENSE) und die Herkunftsangaben der Quelldateien gehören zur Übernahme. Die synthetische [Fassadenszene](tests/Pruefszene.json) stammt aus der gemeinsamen Koordination vom 21.12.2026.

## Einbau

Die führende Fassung liegt im privaten Repository [KION-OV/ansicht3d](https://github.com/KION-OV/ansicht3d). Jede Anwendung baut ihre geprüfte Version direkt aus `module/ansicht3d`. So bleiben ältere Projekte reproduzierbar. Zum Bauen genügen der jeweilige Quellbaum und die in seiner Cargo-Sperrdatei genannten, lokal verfügbaren Abhängigkeiten. Die Aktualisierung erfolgt bewusst im Entwicklungszweig des Produkts.

```toml
[dependencies]
ansicht3d = { package = "kionov-ansicht3d", path = "module/ansicht3d", version = "=0.2.1", features = ["nativ", "plan"] }
```

| Merkmal | Einsatz |
| --- | --- |
| Standard | egui 0.31.1 mit CPU-Rasterung, geometrischer Auswahl, Ebenen, Schnitten und Messung |
| `plan` | `plan::Grundlage` und `plan::Fenster` für geprüfte KPLAN-2-Abbilder, dazu konkave Platten und horizontale Zonengrenzen |
| `gpu` | WGPU für Anwendungen mit eigenem eframe-Start. 32-Bit-Tiefe und `ansicht3d::gpu::gpu_init(cc)` im Fensterkonstruktor verwenden |
| `nativ` | Desktopstart über `ansicht3d::nativ::starten` mit WGPU und CPU/Glow. Bei WGPU-Initialisierungsfehlern vor dem Programmstart steht derselbe einmalige Konstruktor für Glow bereit |

Nutze pro gleichzeitig sichtbarer Zeichenfläche einen eigenen `Viewer`. Das Fachmodell und die Kamera bleiben zwischen Bildern erhalten. Mit `KIONOV_3D_DIAGNOSE=1` meldet der native Start den verwendeten Grafikadapter oder den CPU-Modus in der lokalen Fehlerausgabe.

### Eine Version übernehmen

Im zentralen Repository den geprüften Commit auschecken. Python ab 3.11 genügt für das Werkzeug. Als Ziel jeweils den Ordner mit der Cargo.toml der Anwendung angeben. Im PLAN-Repository ist das `Plan-Rust`, in BUILDINGPHYSICS `Buildingphysics-Rust`.

```powershell
python -B Werkzeuge/uebernehmen.py --check
python -B Werkzeuge/uebernehmen.py --installieren "C:\Projekte\KIONOV-view"
cargo tree --offline --depth 1 --manifest-path "C:\Projekte\KIONOV-view\Cargo.toml"
python -B Werkzeuge/uebernehmen.py --check "C:\Projekte\KIONOV-view"
cargo test --locked --offline --manifest-path "C:\Projekte\KIONOV-view\Cargo.toml"
```

`module/ansicht3d.json` hält Paket, Version, Commit, Pfad, Merkmale und SHA-256 der Prüfliste fest. Das Werkzeug vergleicht alle Dateien und den Cargo-Eintrag, erkennt Zusatzdateien und lehnt veränderte Kopien sowie Verzeichnisverweise ab. Beim Wechsel der Version werden Paket und Versionsbindung gemeinsam ausgetauscht. Weitere Sperrdateien wie `Linux/Cargo.lock` im Fachprojekt aktualisieren. Im Produkt anschließend die Änderungen prüfen und mit seinen Tests sichern.

Eine Änderung der Engine beginnt in der zentralen Fassung. Nach der Bearbeitung `cargo fmt --all` und `python -B Werkzeuge/uebernehmen.py --pruefliste` ausführen. Paket, Prüfliste und Tests im selben Commit speichern. Änderungen vor der Übernahme in die Programme mit der gemeinsamen Szene prüfen.

### PLAN-Datei und Rücksprung

Der Host öffnet seine Datei mit dem vorhandenen Leser und prüft Berechtigung und Revisionskette. `Grundlage::kplan` bekommt den Projektkopf, die freigegebenen Objektzeilen, Revisionsnummer und Prüfwert aus genau diesem Stand. Objektzeilen nach Token sortieren. Die Anzeige liest keine Datenbank und schreibt keine Projektdatei. Pro Modell genügen eine Grundlage und ein eigener Fensterzustand je Anzeige.

`Fenster::zeigen` erhält die unabhängig aufgelösten Werte für Projekt, Modell, angezeigte Revision und Revisionsprüfwert. Weichen sie ab, verwirft es die bisherige Ansicht. Der Host prüft die Berechtigung bei jedem Standwechsel. Gibt eine lokale Einmodelldatei keine Modellkennung an, dient ausschließlich für die Anzeige die Projektkennung. Widersprüchliche Modellkennungen sperren die Ansicht.

Die Rückgabe `Wahl::Objekt` enthält den unveränderten Token und das Geschoss. Vor einem Sprung in die Fachfunktion ordnet der Host den Token seinem aktuellen Bestand zu. Eine zusätzliche Dach- oder Deckenfläche kann ohne eigenen Eintrag in einer 2D-Liste bleiben. Ein leerer Klick löst die Auswahl. Die gemeinsame Ansicht öffnet das ganze Modell oder ein Geschoss. In **Ebenen** werden Bauteilgruppen gefiltert, in **Ansicht** Blickrichtung, Auswahlfokus und Transparenz eingestellt. **Schnitt** wählt Achse, Lage und Richtung. **Messen** erfasst zwei Punkte der sichtbaren Geometrie in Metern.

Das Vergleichsmodell umfasst unter anderem Wände mit Öffnungen, Platten, Dächer, gerade Treppen, Zeichnungslinien und Technikpunkte. Unvollständige Geometrie wird über `Gebaeude::hinweise` kenntlich gemacht. Die CAD-Bearbeitung, Eingabedaten, Berechnungen und die Auflösung fachspezifischer Kennungen bleiben in der Anwendung. Ein übereinstimmender Geometrieprüfwert belegt den gleichen übergebenen Ausschnitt. Über Vollständigkeit des CAD-Projekts oder die fachliche Freigabe entscheidet er nicht.

### Mit Ebenen und Rücksprung zum Bauteil

Erzeuge eine `Ansicht` beim Modellwechsel und bewahre sie im jeweiligen Fenster auf. Der Aufruf `zeigen` zeichnet die vorhandenen Ebenen, die Kamerawerkzeuge und das Modell. Die Rechte prüft das Fachprogramm vor der Anzeige.

```rust
use kionov_ansicht3d::{Ansicht, Kennung, Paket, Stand};
use std::collections::BTreeMap;

fn laden(paket: Paket, erwartet: &BTreeMap<String, Stand>) -> Result<Ansicht, String> {
    Ansicht::neu(paket, erwartet)
}

fn zeichnen(
    ui: &mut egui::Ui,
    ansicht: &mut Ansicht,
    erwartet: &BTreeMap<String, Stand>,
) -> Result<Option<Kennung>, String> {
    let a = ansicht.zeigen(ui, erwartet, egui::vec2(ui.available_width(), 420.))?;
    if let Some(t) = a.treffer {
        let objekt = ansicht.aufloesen(&t, erwartet)?;
        return Ok(Some(objekt.clone()));
    }
    Ok(None)
}
```

Beim ersten Öffnen einer schmalen Szene richtet der Viewer die Kamera so aus, dass ein einzelner Träger oder eine Wand nicht nur als Kante erscheint. Die Funktion `Blick::startwinkel` erhält bereits gesetzte Blickwinkel. `Blick::breitseite` richtet die Kamera bei Bedarf senkrecht zur horizontalen Hauptachse aus. Beide berücksichtigen die Y-Konvention der Szene.

Der niedrigere Einstieg `Paket::bauen` und `Viewer` bleibt für eigene Bedienleisten verfügbar. `Ansicht::filtern` blendet die genannten Ebenen aus, `objekte` findet alle sichtbaren Zuordnungen zu einem Quellbezug und `fokus` passt die Kamera auf eine Gruppe ein. Ein Wechsel der Quelle, Ebene oder Projektionslage macht den früheren Bildschirmtreffer ungültig. Bei `Aktion::sicht_geaendert` abgeleitete Bildangaben und alte Sprungziele verwerfen. Ein Klick in demselben Bild kann bereits einen neuen Treffer liefern.

`erwartet` stammt aus den unabhängig überprüften Daten des Fachprogramms. Vergleiche Projekt, Modell, Revision und Prüfwert vor dem Erstellen der Ansicht und erneut beim Rücksprung, nach einer Revision und vor einer Ausgabe. Verwirf eine nicht mehr zugängliche Szene im Host. Die Prüfung kontrolliert Herkunft und Struktur. Sie ersetzt weder die Rechteprüfung noch eine fachliche Prüfung der Geometrie.

## Geometrie und Rückweg

- Weltkoordinaten in Metern als `[f64; 3]`, rechtshändig, Z nach oben, in Draufsicht +Y nach oben. Der Renderweg zieht den Szenenursprung vor der Umwandlung in `f32` ab.
- Für eine PLAN-Zeichnung mit Y nach unten verwende `Herkunft::PlanYAbwaerts` genau einmal. `punkt` spiegelt Y, `dreieck` passt zusätzlich die Reihenfolge der Ecken an und `winkel` den Drehsinn in der XY-Ebene. Bereits aufbereitete Geometrie der Bauphysik verwendet `Herkunft::ZOben`. Bei alten Daten prüft der Leser die Orientierung vor dem Aufbau.
- Ein `Paket` enthält die Stände und zugehörige `Objekt`-Einträge. `layer` und `id` sind zusammen eindeutig. Die `gruppe` verbindet Modellobjekt und Darstellung, etwa Fenster und Variante. Gleichlautende Kennungen aus fremden Projekten im Adapter mit einem eindeutigen Präfix versehen.
- Jedes Objekt erhält mindestens einen `Bezug`. Verwende den unveränderten PLAN-Token oder für ein eigenes Objekt eine stabile Fachkennung. Ein Sturz oder Verbindungsmittel kann mehrere Quellen haben. Bei mehreren Trefferrückbezügen bietet der Host die passenden Objekte zur Auswahl an. Die Raster-ID lebt nur bis zum nächsten Bildaufbau.
- Eine Änderung der sichtbaren Ebenen erzeugt ein neues `Modell` über `bauen`. `Viewer::auf_gruppe` fokussiert die Zuordnung aus einer Liste. `Aktion::treffer` enthält beim Klick die Kennung, die Stände und den Weltpunkt. Bei einem Klick ins Leere ist `geklickt` wahr und `treffer` leer. `mass` enthält ΔX, ΔY, ΔZ und den räumlichen Abstand in Metern.
- Für große Fachmodelle kann der Host die vorhandenen Geometriedaten direkt als `Szene` ausleihen. `Bild`, `treffer::Index` und der GPU-Pass greifen auf dieselbe Geometrie zu. Das Fachprogramm ist in diesem Weg selbst für gültige Indizes, Revisionen, Grenzen und die Orientierung verantwortlich.

## Anschluss an die Bauphysik

PLAN und die native Bauphysik verwenden im abgeglichenen Stand egui 0.31.1. Die Bauphysik kann die Crate im Standardumfang auch ohne eframe verwenden. Die Zuordnung zu den Studienobjekten hält ihr Adapter.

1. Unterscheide einen bereits nach +Y oben ausgerichteten Analyseexport von CAD-Rohdaten. Verwende für die Ausgabe des bestehenden Bauphysiklesers `Herkunft::ZOben`. Die Fensteröffnung bleibt ein Ausschnitt in der Wand. Die Fenstergeometrie liegt auf einer eigenen Ebene.
2. Verknüpfe eine Fensterstudie über zwei Bezüge mit dem eigenen Variantenobjekt und dem ursprünglichen PLAN-Fenster. Fenster und Variante erhalten dieselbe Gruppe. Für ein Dach ohne PLAN-Token genügt der nachgewiesene Fachbezug.
3. Löse beim Sprung in Grundriss oder Studie die Quellen neu gegen die aktuelle Studie auf. Übernimm einen Raumindex erst, wenn die zugehörige stabile Kennung eindeutig zugeordnet ist. Ist das Fenster im Grundriss ausgewählt, ermittle mit `objekte` die passenden Darstellungen und fokussiere die gemeinsame Gruppe. Eine unklare Auswahl bleibt zur Entscheidung offen.
4. Bei einer geänderten Studie die Rechte prüfen und das Paket neu erzeugen. Das Umschalten einer Ebene löst keine thermische Berechnung aus. Die [synthetische Szene](tests/Pruefszene.json) prüft unter anderem die Fenster an unterschiedlichen Positionen, 12 mm Ebenenabstand und einen Sturz mit drei Quellen.

## Prüfung

```powershell
cargo test --locked --offline --no-default-features
cargo test --locked --offline --features plan
cargo test --locked --offline --all-features
```

Für den Programmvergleich eine synthetische, freigegebene KPLAN-Datei und die vollständigen Pfade der gebauten Anwendungen angeben. Bei BUILDINGPHYSICS muss der zum Programm gehörende PlanReader daneben liegen. Der Vergleich prüft alle abgegebenen Geometrie- und Quellenwerte sowie die unveränderte Eingabedatei. Mit `--ohne-hinweise` müssen alle Teilgeometrien ohne Hinweise eingelesen worden sein. Das Ergebnis enthält weder den Projektpfad noch Bauteildaten.

~~~powershell
python -B Werkzeuge/abgleich.py --ohne-hinweise Referenzhaus.kplan .\Programme\kionov-plan.exe .\Programme\kionov-view.exe
~~~

Die synthetische Szene umfasst eine Wand, Öffnungen, einen Sturz, eine Zone und eine um 12 mm versetzte Variante bei großem Weltursprung. Raster und Sehstrahl werden auch bei Schnitt, ausgeblendeten Ebenen und unterschiedlichen Quellständen verglichen. Weitere Tests prüfen das PLAN-Abbild, die Geschosshöhen, echte Öffnungen, die Revisionssperre und den Flächeninhalt ausgesparter Polygone. Der Gerätetest des WGPU-Passes erfolgt im laufenden Fachprogramm.
