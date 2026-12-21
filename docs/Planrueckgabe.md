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
