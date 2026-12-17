# KIONOV.plan und Astra in KIONOV.survey

## Im aktuellen Programm

Der lokale Leser öffnet einen gespeicherten Stand im SQLite-Format 2. Die Verbindung ist schreibgeschützt. Header, Schema, Revision und SHA-256-Prüfwerte der Daten werden geprüft. Die Objektverweise müssen mit den Ebenen und den zugehörigen Wänden übereinstimmen. Ein fremdes Format, eine unvollständige Zuordnung oder beschädigte Prüfdaten führen zu einer Fehlermeldung. Der bisher geöffnete Stand bleibt verfügbar.

Je Ebene zeigt die Fachansicht „Bezugspunkte für die Aufnahme“. Grundlage sind die übernommenen Zeichenobjekte. Wände und Öffnungen für den Abgleich vor Ort. Die Anzeige macht keine Annahmen zu unbekannten fachlichen Eigenschaften.

Der Arbeitsentwurf im Format `kionov.fach/1` enthält Modul, Projekt, Revision, Prüfwert und Bearbeitungszustand. Ein anderer Quellstand wird beim Laden abgewiesen. Speichern verwendet einen neuen Namen und prüft das Ergebnis durch Wiederlesen. Die Quelle bleibt unverändert. Zwischenstände sind lokal. Eine Serververbindung ist nicht erforderlich.

## Vorgeschlagene Übergabe

Die beiden eingecheckten JSON-Dateien enthalten ein synthetisches Modell und die erwartete Übergabe für dieses Modul. Sie sind Entwicklungsbeispiele und keine direkt in PLAN zu öffnenden Projektdateien.

- [Synthetischer Quellstand P27](../beispiele/PLAN-P27.json)
- [Auftrag und erwartetes Ergebnis](../beispiele/uebergabe.json)
- Modulkennung survey im Vertrag kionov.plan-handoff/1
- Fachaktion proposeElements mit Fokus auf W-07, EG

### Daten aus PLAN

Projekt, Grundstück, Vermessungsbezug, Geschosse, vorhandene Räume, Bauteile, Bestandsgrenzen und gesperrte Kanten. Bei einem neuen Aufmaß genügt ein leeres PLAN-Projekt mit vorläufigem Bezug.

### Fachdaten ergänzen

Fotos, Videos, Laserscans und Feldmaße ergänzen das PLAN-Projekt. SURVEY registriert sie, rekonstruiert den Bestand und führt die Messbelege.

### Bei neuer Revision

Fixierte Geometrie schützen. Ein veränderter Ursprung verlangt eine neue Einpassung und unabhängige Kontrolle vor einer metrischen Übernahme.

### Rückgabe an PLAN

Bearbeitbare Bauteile und Beziehungen mit Messherkunft, offenen Maßen, Korrekturen und stabiler ID-Zuordnung.

## Astra anbinden

1. Für den gewählten Bereich nur zulässige Daten aus dem bestätigten Quellstand lesen. Den Umfang und fehlende Werte sichtbar machen.
2. Einen typisierten Auftrag mit Projekt, Revision, Prüfwert und eindeutiger Vorgangskennung erstellen. Den Auftrag fachlich validieren, bevor ein Werkzeug läuft.
3. Das Werkzeug erzeugt einen Entwurf mit Quellen und Annahmen. Änderungen am Quellstand während des Laufs führen zu einem sichtbaren Konflikt.
4. Betroffene Objekte markieren, die vorgeschlagene Änderung erklären und Korrekturen zulassen. Übernehmen und Rücknahme protokollieren.
5. Nur eine berechtigte Person entscheidet über die Weitergabe. Das Ergebnis muss erneut gegen den Ausgangsstand geprüft werden. Einen identischen Auftrag höchstens einmal anwenden.

Der aktuelle Astra-Bereich verwendet lokale Regeln aus [fach.rs](../src/fach.rs) und dem [Wandpiloten](Wandpilot.md). Die Testausgabe enthält request und result gemäß [Koordination](Koordination.md). thicknessM bleibt ohne Messung null. toPlan bleibt offen, solange die geprüfte räumliche Zuordnung fehlt. Modellzugriff, KI-Dienst, Werkzeugberechtigungen und sicherer Rückkanal sind getrennte Entwicklungsaufgaben.
