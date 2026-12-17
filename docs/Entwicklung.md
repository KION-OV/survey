# Entwicklung von KIONOV.survey

Der eigenständige Einstieg liegt im Wurzelverzeichnis. Änderungen am Vorgängerprojekt sind für den Build nicht erforderlich.

## Herkunft

Aus [KIONOV.plan, Stand bf3fb6e](https://github.com/KION-OV/plan/tree/bf3fb6e9d36e84566173108fdfd9dc15e7b3aee5/Plan-Rust) wurden die nativen Marken- und Navigationselemente, die Grundlage der SQLite-Leseschicht, eingebettete Schriften und Symbole sowie der optionale Zig-Adapter übernommen und angepasst. Die Arbeitsfläche, die Fachlogik, der Entwurfsspeicher und die anwendungsspezifischen Tests liegen in diesem Repository. Maßgeblich für neue Oberflächen ist [KIONOV Apps 1.1](../KIONOV-Design/Standard.md).

## Code lesen

| Datei | Aufgabe |
|---|---|
| [main.rs](../src/main.rs) | Programmstart, Kommandozeile, lokale Sichtprobe |
| [app.rs](../src/app.rs) | Arbeitsbereich, Suche, Astra, Tastatur, Verlauf und Wechsel des Modells |
| [design.rs](../src/design.rs) und [anzeige.rs](../src/anzeige.rs) | Schriften, Menü, Symbole, Farben, Kennzahlen und Zeichenflächen |
| [profil.rs](../src/profil.rs) | Identität und Einstiegstexte von KIONOV.survey |
| [fach.rs](../src/fach.rs) | Fachzustand, Eingabeprüfung, lokaler Vorschlag und Arbeitsfläche |
| [auswertung.rs](../src/auswertung.rs) | Bezugspunkte für die Aufnahme |
| [kplan.rs](../src/kplan.rs) und [plan.rs](../src/plan.rs) | SQLite-Leser, Inhaltsprüfung, Typzuordnung und Ebenen |
| [ansicht.rs](../src/ansicht.rs) | Grundriss, Objektliste, Filter, Zoom und Auswahl |
| [entwurf.rs](../src/entwurf.rs) | Eigenes JSON-Format mit Versions- und Projektbindung |

## Windows

Mit vollständigem Rust- und C-Werkzeugsatz funktionieren die Cargo-Befehle aus der [Startanleitung](../README.md). Alternativ reicht in PowerShell `./Bauen.ps1 test`, anschließend `./Bauen.ps1 start`. Der Schalter `-Offline` setzt einen vorbereiteten Cargo-Cache voraus.

Ein vorhandener Satz Windows-GNU-Werkzeuge kann über `-Werkzeuge` oder die Prozessvariable `KIONOV_RUST_TOOLS` angegeben werden. Dazu gehören die Toolchain `stable-x86_64-pc-windows-gnu`, die Binutils in `ucrt64/bin`, Zig in `zig/ziglang/zig.exe` und die Adapter `kplan-cc.exe` und `kplan-ar.exe` im Werkzeugverzeichnis. Beide Adapter verwenden den Quelltext [zig.rs](../Werkzeuge/zig.rs). Das Skript setzt die benötigten Prozessvariablen für einen Aufruf und stellt sie anschließend zurück. Dieser Weg ist optional.

## Lokale Tests

Die Tests legen eine kleine synthetische SQLite-Datei für den Import an und prüfen auch Fehlerfälle. Dazu kommen die fachliche Rechen- oder Eingabeprobe, die Gruppierung nach Geschoss, der Entwurfswechsel, die Suche sowie die Navigation mit mehreren Fensterbreiten. Ein Entwurf wird nach dem Schreiben neu eingelesen. Eine fremde Revision darf ihn nicht übernehmen.

Zum Prüfen im Fenster das Menü wechseln, eine leere Suche testen, eine Kennung wählen, eine Notiz ändern und einen Projektwechsel abbrechen. Die Änderung muss erhalten bleiben. Entwurf als neue Datei speichern, erneut öffnen und das Originalprojekt auf identischen Inhalt prüfen. Die Statuszeile unterscheidet Beispiel und schreibgeschützte Quelle.

Die Sichtprobe in diesem Repository stammt aus der nativen Windows-Anwendung. Die Layouttests arbeiten zusätzlich mit virtuellen Eingaben. Ein Cross-Check für Linux ersetzt keinen Start auf dem Zielgerät. Eine vollständige Abnahme in Grat, auf Touchgeräten, mit Screenreader und in weiteren Sprachen steht aus.

## Grenzen des aktuellen Stands

Die erste Sichtung zählt Dateiendungen. Das [räumliche Aufmaß](Aufmass.md) trennt Bildrekonstruktion, Einpassung und Bauteilbearbeitung. src/spatial.rs verwaltet den Arbeitsstand, src/spatial.py verarbeitet Messdaten, src/sfm.py führt COLMAP aus. Die [Einzelansicht](Wandpilot.md) bleibt für ebene Wandzuschnitte verfügbar. Die Startansicht und ihre Maße bleiben synthetisch.

Das Programm verwendet keine Telemetrie und benötigt für die lokalen Beispiele keinen Netzzugriff. Aus Quellstand und Nutzertexten können vertrauliche Daten in einem selbst gespeicherten Entwurf entstehen. Nur synthetische Testfälle in dieses Repository aufnehmen. Das betrifft auch Bildschirmfotos und Ausgaben der Kommandozeile.
