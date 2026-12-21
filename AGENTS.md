# Arbeiten an KIONOV.survey

Dieses Repository enthält die eigenständige Rust-Anwendung für Agentengesteuertes Scan-to-BIM. Schreibe in natürlicher, moderner Sprache. Berücksichtige den [App-Standard](KIONOV-Design/Standard.md) und die [Produktanforderungen](docs/Produkt.md). Prüfe vor dem Ändern den aktuellen Branch und die lokalen Änderungen. Erhalte fremde Arbeit.

## Fachlicher Rahmen

- KIONOV.plan liefert die Modellgrundlage. Öffne .kplan nur lesend. Binde den lokalen Entwurf an Modul, Projekt, Revision und Prüfwert. Gib Änderungen als nachvollziehbaren Vorschlag zurück.
- Trenne echte Quelldaten, Testdaten und Prognosen. Stelle eine fehlende Fachangabe als offen dar. Verwende dafür keinen stillen Beispielwert.
- Der Agent hat keinen Eigennamen. Verwende „KI-Agent“ oder „Agent“ und nenne das Modell separat in der Modellauswahl.
- Der KI-Agent zeigt den betroffenen Bereich, die Annahmen und die geplante Änderung. Die Person kann den Vorschlag ändern, übernehmen und zurücknehmen. Eine Freigabe, Publikation oder Nachricht erfordert immer eine eigene autorisierte Handlung.
- Die Sichtung klassifiziert Dateiendungen. Sie liest keine Bildinhalte und rekonstruiert noch keine Geometrie. Nur Anzahlen und Auswahl werden gespeichert. Die Maße und die Visualisierung des Beispiels sind synthetisch.

## Entwicklung und Prüfung

- Baue aus diesem Verzeichnis mit dem eingecheckten Cargo.lock. Halte den Stand ohne benachbarte Repositories startfähig. Vermeide lokale Pfade und private Laufzeitabhängigkeiten.
- Teste die Fachlogik und den tatsächlichen Einstieg. Prüfe mindestens `cargo fmt --all -- --check`, `cargo test --locked` und `cargo build --locked`. Die Anleitung enthält eine Sichtprobe für KIONOV.survey.
- Bei Änderungen an der Oberfläche auch 1440 × 900, 1280 × 720, 720 × 620, Suche, Tastatur, Abbruch, Auswahl und den Umgang mit ungesicherten Änderungen prüfen. Getestete Plattformen und offene Punkte im Ergebnis unterscheiden.
- Halte Code, Tests und Dokumentation zusammen. Prüfe vor dem Commit die vorgemerkten Dateien. Sichere freigegebene Änderungen ausschließlich im zugehörigen privaten Repository und lies den entfernten Commit zurück. Keine Zugangsdaten, echten Projektdateien, Datenbankkopien, lokalen Builds oder Sicherungen einchecken.
