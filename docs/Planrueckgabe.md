# PLAN-Rückgabe im räumlichen Aufmaß

## Entwurf prüfen und speichern

1. Gespeicherte `.kplan` öffnen und den persönlichen PLAN-Auftrag ausdrücklich verknüpfen. Für eine begrenzte CAD-Übernahme muss der Fokus die bestehende Wand oder die dauerhafte Geschosskennung enthalten. Ein alter Geschossname bleibt lesbar, reicht dafür allein aber nicht aus.
2. Wand und Öffnungen messen und kontrollieren. Für eine Korrektur das PLAN-Ziel jeder betroffenen Wand und Öffnung ausdrücklich auswählen. Ein leeres Ziel bedeutet Neuanlage. Profilwände bleiben dem Profilvergleich vorbehalten.
3. Unter **Öffnungen für PLAN auswählen** einzelne Öffnungen bei Bedarf zurückstellen. Die Prüfung umfasst weiterhin das vollständige Messobjekt. Die Teilauswahl gilt nur für PLAN und bleibt im Fachentwurf gespeichert. Geänderte Zuordnungen oder Maße erfordern eine neue Entscheidung. Die IFC-Ausgabe bleibt vollständig.
4. **Vorschau der PLAN-Zuordnungen** zeigt Mittelachse, Richtung, Maße, Differenzen und erhaltene Öffnungen. Deren Station bleibt am Wandanfang fest. Bei einer verschobenen Wand ändert sich dadurch auch ihre Lage im Raum. Zusätzliche Öffnungen dürfen sie nicht überdecken. Für den Achsvergleich gelten die halbe belegte Dicke, die 1-mm-Grenze von PLAN für gleiche Endpunkte und die Messgrenze bei weitgehend deckungsgleichen parallelen Wänden.
5. **Auswahl, Quellen und PLAN-Auftrag prüfen**, anschließend **PLAN-Entwurf speichern**. SURVEY prüft den aktuellen Quellstand und den Auftrag erneut. Es schreibt `survey.candidates.json` und `Messbericht.txt` in den gewählten Ordner und liest beide wieder ein. Die Grenze beträgt je Datei 32 MiB und je Auftrag 10 000 Wände. Der Bericht enthält den Änderungsvergleich. Die Datei verwendet weiterhin `kionov.plan-handoff/1` und `survey.candidates`.

## Wiederholung und spätere Korrektur

Die Pfade zu eigenen Aufmaßen bleiben im lokalen Fachentwurf. Die Prüfung verwendet sie vor der Ausgabe erneut. Weder die PLAN-Rückgabe noch der Exportverlauf enthalten diese Pfadliste.

**PLAN · Exportverlauf und lokale Rücknahme** zeigt Ausgaben nach Projekt, Modell, Revision, Vorgang und Objekt. Der persönliche Verlauf liegt neben den bisherigen Vorgangsprüfwerten in `.kionov/plan/survey/verlauf`. Er enthält Geometrie, Kennungen, Prüfwerte und gegebenenfalls den Korrekturgrund. Er bleibt unabhängig vom Rückgängig-Verlauf des Aufmaßes. Die lokale Ablage ist keine Empfangsbestätigung.

- **PLAN-Entwurf erneut lesen** vergleicht den gewählten Entwurf mit dem lokal gespeicherten Prüfwert und bei neuen Ausgaben mit dem zugehörigen Messbericht. Bei älteren Ausgaben ohne Verlauf ist nur die JSON-Prüfung möglich. Ohne lokalen Vorgangsprüfwert ist keine gesicherte Zuordnung möglich.
- Derselbe Vorgang erlaubt nur identischen Inhalt. Im selben Ordner wird die Ausgabe erneut geprüft, in einem freien Ordner entsteht eine Kopie. Bestehende Dateien werden nicht überschrieben. Nach unvollständiger Ausgabe den identischen Inhalt in einem freien Ordner erneut speichern.
- Für Änderungen einen neuen Auftrag verknüpfen. Bei möglichen Wiederholungen zuerst den früheren Vorgang in PLAN prüfen und den Grund für die erneute Ausgabe dokumentieren. Eine bereits übernommene Neuanlage über den aktuellen PLAN-Stand und die dortigen Zielkennungen korrigieren.
- Bei neuer Revision die gespeicherte Quelle öffnen und im leeren Aufmaß **Frühere PLAN-Revision neu zuordnen** wählen. Frühere Kennungen und geometrische Treffer dienen nur zur Orientierung. Wand und Öffnungen neu zuordnen, einpassen und unabhängig kontrollieren. Keine Zuordnung wird aus ähnlicher Geometrie abgeleitet.

## Rücknahme

Nach erneutem Lesen lassen sich eine Wand aus der lokalen Auswahl nehmen, einzelne Öffnungen für PLAN zurückstellen oder spätere Maßänderungen einzeln auf den ausgegebenen Stand zurücksetzen. Die App prüft dafür unter anderem Quelle, Messlauf, Ziel, Wandrichtung, Fixierungen und abhängige Öffnungen. Geänderte Geometrie erneut kontrollieren. Strg+Z nimmt den lokalen Arbeitsschritt zurück. Strg+S sichert den Fachentwurf.

Die ausgegebenen Dateien bleiben unverändert. CAD-Prüfung, Maßbindungen, Übernahme und Rücknahme einer übernommenen Änderung erfolgen in PLAN. Dort umfasst die Rücknahme den Journalvorgang mit seinen abhängigen Öffnungen. Änderungen im Ziel können sie verhindern. SURVEY erteilt keine Freigabe und schreibt nie in die `.kplan`.

## PLAN-Importbeleg ausdrücklich lesen

Öffne das gespeicherte PLAN-Modell. Ziehe `survey.receipt.json` direkt auf das SURVEY-Fenster. Liegt das Rückgabepaket in einem anderen Ordner, ziehe die Belegdatei und `survey.candidates.json` gemeinsam auf das Fenster. Der Messbericht bleibt beim Rückgabepaket. Vom Terminal aus öffnet `kionov-survey Projekt.kplan survey.receipt.json` die Prüfung, wenn Beleg und Rückgabepaket zusammenliegen. Die Vorschau verändert weder das Modell noch den Entwurf.

Alternativ im räumlichen Aufmaß **PLAN-Importbeleg prüfen** wählen und die von PLAN gespeicherte `survey.receipt.json` öffnen. Liegen `survey.candidates.json` und `Messbericht.txt` im selben Ordner, prüft SURVEY die drei Dateien zusammen. Bei getrennter Ablage fragt SURVEY nach dem Rückgabepaket oder verwendet das bereits über **PLAN-Entwurf erneut lesen** gewählte Paket. Die Vorschau zeigt beide Pfade und für jedes Objekt den gemeldeten Stand. Vor **Beleg zuordnen** oder **Als historischen Beleg ablegen** die Kennungen und die Revision kontrollieren. Bei einer Änderung zwischen Vorschau und Bestätigung wird der Vorgang gestoppt. Erst das Speichern des Fachentwurfs hält den Beleg dauerhaft fest.

SURVEY prüft das Paket, den persönlichen Vorgangsprüfwert, den lokalen Verlauf und den zugehörigen Messbericht erneut. Alte Ausgaben ohne Berichtsprüfwert bleiben vergleichbar, lassen sich hier aber nicht als geprüfter Empfang zuordnen.

Der Beleg ist eine Meldung zu einem gespeicherten Stand. Er erteilt keine Rechte. Für den Vergleich mit dem Modell die zugehörige aktuelle `.kplan` öffnen. Bei einem anderen aktuellen Prüfwert erscheint die Meldung als historisch. Die Reihenfolge des Einlesens bestimmt keine neueste Revision. Ohne Eintrag für eine Kennung gilt nur der Export als belegt. Derselbe Beleg bleibt beim erneuten Lesen einmal vorhanden. Widersprüche ersetzen keine ältere Meldung. Die Belege beim Speichern im Fachentwurf sichern.

| Feld | Prüfung |
|---|---|
| schemaVersion, source, appId | kionov.survey-receipt/1, KIONOV.plan, survey |
| projectId, modelId, revisionId, snapshotHash, operationId | Exakt wie in request der geprüften Ausgabe |
| candidateHash | SHA-256 als 64 kleine Hexzeichen über den vollständigen kompakten JSON-Wert entsprechend Ausgabe.inhalt in src/spatial/protokoll.rs. Für Rust den eingelesenen serde_json::Value mit serde_json::to_vec serialisieren. Der Hash der eingerückten Datei weicht ab. |
| currentRevisionId, currentSnapshotHash | Gespeicherter aktueller PLAN-Stand, Prüfwert mit Präfix sha256: wie bei planauftrag::snapshot |
| objects | Eindeutige SURVEY-id und dauerhafter PLAN-token je gemeldetem Objekt. state ist applied, changed, missing oder undone. |

Bei passendem aktuellem Stand vergleicht SURVEY übernommene Wände und Öffnungen zusätzlich mit der Geometrie. Eine fehlende Kennung ist keine Rücknahme. Änderungen und Rücknahmen erfolgen ausschließlich in PLAN.

Das [synthetische Paket](../beispiele/Synthetisch/survey.candidates.json) und der [synthetische Beleg](../beispiele/Synthetisch/survey.receipt.json) gehören zum Test des Exportverlaufs. Der Test erzeugt Vorgangsmarke und Bericht in einem temporären Verzeichnis. Die Beispiele enthalten keine echten Aufträge und können allein keine geprüfte Rückmeldung erzeugen.

### Prüfung mit gespeicherten Ständen aus PLAN

Für die gesonderte Schnittstellenprüfung zeigt `SURVEY_PLAN_PROBE` auf einen Ordner mit synthetischen `Stand-1.kplan` bis `Stand-4.kplan`, dem Rückgabepaket sowie den PLAN-Belegen im Ordner selbst, in `Aenderung` und in `Ruecknahme`. Der Fall verwendet die Wand W und das Fenster F. `cargo test --locked gespeicherte_plan_staende_mit_belegen -- --ignored` baut den persönlichen Exportverlauf und den Testbericht in einem temporären Verzeichnis auf. Die gespeicherten Modelle und Belege bleiben unverändert. Der Test umfasst auch eine nachträgliche Änderung des Berichts, wiederholtes Einlesen, falsche Zielkennung, historischen Stand und einen Modellwechsel während der Vorschau. Die Bedienung in PLAN und die Aufnahme an einem realen Gebäude sind eigene Prüfungen.

Für die mobile Gegenprobe zusätzlich `SURVEY_MOBIL_PROBE` auf die verschlüsselte `Edge/Probe.kaufnahme` aus der [Browserprüfung](../Mobil/Lesen.md#entwicklung) setzen. `cargo test --locked fenster_von_plan_ueber_mobil_zur_vorschau -- --ignored` erstellt in einem abgeschotteten Prozess einen synthetischen Testauftrag für das Fenster in Stand 3. Der Test öffnet den Auftrag im Offline-Assistenten, übernimmt die revidierte Aufnahme, prüft den gespeicherten Fachentwurf und liest Kandidaten und Messbericht mit dem lokalen Vorgangsprüfwert zurück. Für den Vergleich beider 3D-Ansichten gibt es `python Werkzeuge/Plan-Vergleich.py --help`. Die ursprüngliche Vergleichsserie und der erneute, durchgängige Dateitest sind getrennte Fälle. Für die vollständige Gegenprobe erteilt PLAN den Auftrag, übernimmt den neuen Vorschlag, speichert das Modell und erzeugt die neuen Belege. Für diese Serie erwartet die Prüfung zusätzlich den ursprünglichen `Messbericht.txt`, bei einem entfernten Fenster auch `Fehlt/Stand.kplan` und `Fehlt/survey.receipt.json`. Die Gegenprobe liest die tatsächlich gespeicherten Stände und vergleicht auch die nicht ausgewählten Nachbarobjekte.
