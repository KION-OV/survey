# KIONOV.survey

**Agentengesteuertes Scan-to-BIM** · Entwicklungsstand 0.1.0

Fotos, Videos und Laserscans in einem Aufmaß zusammenführen. Kameraposen rekonstruieren, Stationen einpassen und geprüfte Bauteile als IFC4 oder PLAN-Entwurf ausgeben. [Einrichtung und Arbeitsablauf](docs/Aufmass.md).

[Arbeitsablauf](#ausprobieren) · [Produktziel](docs/Produkt.md) · [Websitetext](docs/Website.md) · [Arbeitspakete](docs/Arbeitspakete.md) · [Design](docs/Design.md) · [PLAN und Astra](docs/Anbindung.md)

![Laufende Windows-Anwendung KIONOV.survey mit dem synthetischen Teststand](docs/Arbeitsplatz.png)

## Starten

Benötigt werden ein aktuelles stabiles Rust mit Cargo, ein C-Compiler für das mitgelieferte SQLite und eine grafische Umgebung mit OpenGL. Unter Windows ist eine vollständige MSVC- oder GNU-Werkzeugkette möglich. Unter Linux sind die Entwicklungsdateien der verwendeten X11- oder Wayland-Umgebung nötig.

```sh
git clone https://github.com/KION-OV/survey.git
cd survey
cargo run --locked
```

Der erste Build kann Pakete von crates.io laden. Mit vorhandenem Cargo-Cache lässt sich `--offline` ergänzen. Das Programm startet direkt mit Beispieldaten. Ein weiterer Checkout, ein Server und ein API-Schlüssel sind für diesen Stand entbehrlich.

## Ausprobieren

Ziehe zum Beispiel eine JPEG-, eine MP4- und eine E57-Datei gemeinsam ins Fenster. Die Zähler zeigen je eine Quelle. Deaktiviere die Videos und erstelle einen Prüfplan. Er enthält dann keinen Schritt zur Einzelbildauswahl. Im Beispiel liegt das Kontrollmaß 18 mm neben dem Kandidaten, die Vorgabe beträgt 10 mm.

**Eigene Aufnahmen**

Nach dem Öffnen des PLAN-Stands unter Aufnahmen das räumliche Aufmaß wählen. Die [lokalen Werkzeuge](docs/Aufmass.md) verarbeiten JPEG, MP4, E57, PCD, LAS und XYZ. Für eine frontal zugeschnittene Wand gibt es zusätzlich die [Einzelansicht](docs/Wandpilot.md). Startbild und Beispielmaße sind synthetisch.

Astra trennt die lokale regelbasierte Schnellprüfung von der optionalen KI-Anbindung an einen lokalen Inferenzserver. Werkzeugvorschläge prüfen und vor dem Anwenden korrigieren. Die App verschickt keine Nachrichten.

## Mit einem PLAN-Projekt arbeiten

Ziehe eine .kplan-Datei im Format 2 ins Fenster oder öffne sie über **Strg+O**. Beim Projektwechsel wird der gespeicherte Modellstand geprüft. In der Objektliste kannst du nach Art oder Kennung filtern, im Grundriss das Geschoss wechseln, zoomen und Bauteile auswählen. Unter **Projektstand** findest du „Bezugspunkte für die Aufnahme“. Ein Klick auf den Geschossnamen öffnet die entsprechende Ebene.

- **Strg+K** sucht Bereiche und Bauteile. Pfeiltasten wechseln den Treffer. Eingabe öffnet ihn, Esc führt zurück.
- **Strg+S** schreibt den Entwurf in eine neue JSON-Datei. Ein bestehender Dateiname wird abgewiesen. Zum Wiederöffnen zuerst denselben PLAN-Stand laden. Für eine andere Revision desselben Projekts im leeren räumlichen Aufmaß „Frühere PLAN-Revision neu zuordnen“ wählen. Vor der Rückgabe die Quellen neu einpassen und die Objektbezüge prüfen.
- **Strg+Z** und **Strg+Y** nehmen Änderungen zurück oder wiederholen sie. Im Textfeld gilt die lokale Textbearbeitung.
- **F1** öffnet die Hilfe. Bei schmalem Fenster liegen Auswahl und Astra unter **Details**.

Beispieldaten und reale Projekte bleiben getrennt. Der Import erschließt die gespeicherten Zeichenobjekte. Er liefert noch keine vollständige semantische Übergabe zwischen den Programmen.

## Entwickeln und prüfen

```sh
cargo fmt --all -- --check
cargo test --locked
cargo build --locked
cargo run --locked -- --check
cargo run --locked -- --check "Projekt.kplan"
cargo run --locked -- --capture Sichtprobe.png --size 1440x900
cargo run --locked -- --grat
```

`--check` gibt lokal eine JSON-Zusammenfassung aus. Bei echten Projekten kann sie Projektangaben enthalten. Für Screenshots einen freien Dateinamen wählen. `--grat` zeigt den App-Rahmen ohne zweite Wortmarke. Eine Integration in die Systemleiste wird dadurch nicht simuliert.

Für die integrierten Python-Tests SURVEY_PYTHON wie in der [Einrichtung](docs/Aufmass.md) setzen. Das Auftragsregister ist für die PLAN-Rückgabe erforderlich. Ohne Auftrag bleiben lokale Aufmaße und IFC-Ausgaben möglich.

Die [Entwicklungsanleitung](docs/Entwicklung.md) beschreibt die Codebereiche, den optionalen Windows-Build und die Testdaten. [Design.html](docs/Design.html) nach dem Klonen direkt im Browser öffnen. Die Galerie enthält den laufenden Arbeitsplatz und 3 Entwurfsansichten. Die Anzeige auf GitHub funktioniert über [Design.md](docs/Design.md).

Internes KIONOV-Projekt. Die mitgelieferten Schriften und Symbole behalten ihre jeweiligen [Lizenzhinweise](assets/).
