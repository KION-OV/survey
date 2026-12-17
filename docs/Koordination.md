# KIONOV.plan und die elf Fachmodule

**Gemeinsamer Entwicklungsstand vom 17.12.2026** · [Übergabeformat](plan-handoff-v1.schema.json) · [Fachlicher Datenbezug](Anbindung.md) · [Gestaltung](../KIONOV-Design/Standard.md)

Die Gesamtkoordination pflegt die Verträge und Designentscheidungen. Die Module entwickeln ihre Fachfunktionen eigenständig. Jedes Repository enthält eine lokale Kopie dieser Vereinbarung und des Schemas. Ein eigenständiger Build erfordert keinen zweiten Checkout.

## Von PLAN zum Fachmodul

1. **Quelle auflösen.** KIONOV.plan führt das Modell. Die lokale Leseschicht prüft den gespeicherten Stand einer Datei im Format 2 und öffnet ihn schreibgeschützt. Die JSON-Übergabe `kionov.plan-handoff/1` beschreibt einen Auftrag zu diesem Stand. Sie enthält eine Referenz auf die Modelldaten. Der Empfänger braucht zusätzlich den entsprechenden freigegebenen Modellstand.
2. **Identität prüfen.** Projekt, Modell, Revision, Prüfwert und Zugriff müssen zur aufgelösten Quelle passen. Für `snapshotHash` gilt das Format `sha256:` gefolgt von 64 kleinen Hexadezimalzeichen. Der von PLAN vereinbarte Snapshot bestimmt den Hash. Ein Dateihash, ein interner Revisionsprüfwert und der Hash einer Modellübergabe können unterschiedliche Inhalte bezeichnen. Werden Kennungen oder Prüfwerte noch nicht geliefert, bleibt die Übergabe offen. Aus Anzeigenamen, Pfaden oder P27 keine Ersatzwerte ableiten.
3. **Auftrag abgrenzen.** `scope` bestimmt die Datenmenge. `focus` ist die Auswahl innerhalb des Kontexts. Für `wholeBuilding` bleiben alle Geschosse und Abhängigkeiten enthalten. Objektkennungen im jeweiligen Modell und in der passenden Revision auflösen. Fehlende, mehrdeutige oder unberechtigte Referenzen sichtbar behandeln.
4. **Fachdaten aufbereiten.** Für Geometrie im gemeinsamen Bezugssystem Meter, lokale XYZ-Achsen und Z nach oben verwenden. Ursprung, Nordrichtung, Transformation und Einheit der Quelle erhalten. Eine 2D-Zeichnung allein begründet weder Höhen noch eine vollständige Fachgeometrie. Millimeter, Quadratmeter und andere Einheiten ausdrücklich umrechnen. Die Darstellung ändert die Geometrie nicht.
5. **Entwurf zurückgeben.** Ein Fachwerkzeug erzeugt einen nachvollziehbaren Vorschlag. Astra zeigt Herkunft, betroffene Objekte, Annahmen und offene Angaben. Korrektur, Übernehmen und Rücknahme sind getrennte Handlungen. Freigabe und Publikation sind eigene berechtigte Entscheidungen.

## Zuständigkeiten

| appId | scope | tool | Ergebnistyp |
|---|---|---|---|
| struct | wholeBuilding | deriveSystem | structure.proposal |
| cde | drawingRegister | prepareIssue | delivery.draft |
| energy | wholeBuilding | compareRuns | energy.scenarios |
| survey | surveyArea | proposeElements | survey.candidates |
| view | modelView | compareElement | viewpoint.created |
| coordinate | federation | draftTopic | coordination.topicDraft |
| rebar | selectionWithContext | layoutLinks | rebar.layoutDraft |
| timber | selectionWithContext | inspectJoint | timber.check |
| cost | quantities | previewForecast | cost.variance |
| site | releasedPackage | draftQuestion | site.draft |
| schedule | constructionPhase | simulateDelay | schedule.variant |

- **CDE und SITE** unterscheiden neue, geprüfte und zur Ausführung freigegebene Ausgaben. Für SITE gehört `release` mit Verwendungszweck, Ausgabe und Herkunft KIONOV.cde zum Auftrag. Beim Öffnen und vor der Übernahme sind Gültigkeit und Rechte erneut zu prüfen. Ein vorhandener Vermerk allein belegt keine Berechtigung.
- **STRUCT, REBAR und TIMBER** behalten die PLAN-Kennungen. Anschlüsse, Bewehrung und Bemessung brauchen eigene Fachstände. Eine Auswahl dient der Ergebnisdarstellung. Das statische System wird vor einem Gesamtlauf fachlich geprüft.
- **SURVEY, VIEW und COORDINATE** trennen Quelldaten, Registrierung und Anzeige. Relative Geometrie ohne Maßstab bleibt als solche gekennzeichnet. Die Übernahme in PLAN erfordert eine prüfbare Zuordnung.
- **ENERGY, COST und SCHEDULE** referenzieren dieselben Bauteile. Jede Bilanz, Mengenregel und Terminvariante führt ihre eigenen Annahmen und Einheiten. Bei einem Revisionswechsel werden betroffene Ergebnisse als prüfbedürftig markiert.

## Semantik der Dateien

Das Schema beschreibt drei Formen. Der alleinstehende Auftrag und die Hülle aus `fixtureOnly`, `request` und `expected` entsprechen den bestehenden Beispielen. Das Hüllenformat aus `request` und `result` ist die Vereinbarung für die neue Rückgabe. Der Fachinhalt steht unter `result.payload`. Die Module validieren ihn fachspezifisch. Der Transport und die produktive Unterstützung in PLAN sind separate Integrationsschritte. Die lokale Speicherung als `kionov.fach/1` bleibt davon getrennt.

Die Laufzeit vergleicht `baseRevision` mit `request.revisionId` und `undoRef` mit `request.operationId`. Sie prüft zusätzlich den aktuellen Quellstand und die Rechte. Für dieselbe Operation mit identischem Inhalt darf nur ein Ergebnis übernommen werden. Eine wiederverwendete Vorgangskennung mit abweichenden Daten ist ein Konflikt. Bei einer zwischenzeitlichen Modelländerung die betroffenen Objekte erneut zuordnen und den Vorschlag aktualisieren. Kein stilles Überschreiben.

Beispieldaten aus [P27](../beispiele/PLAN-P27.json) und der [Beispielübergabe](../beispiele/uebergabe.json) bleiben klar von Projektinformationen getrennt. Rückgaben haben `automaticApproval=false` und `automaticPublication=false`. Sie lösen keine Zustellung aus.

## Einheitliche Bedienung

Maßgeblich ist KIONOV-Design 1.1. Die gemeinsame Rust-Oberfläche nutzt die bestehenden Markenwerte, Schriften und Symbole aus dem Repository. Die Fachinhalte gehören in den mittleren Arbeitsbereich. Neue Funktionen nutzen die vorhandene Navigation, Suche und Historie.

| Bereich | Gemeinsames Verhalten |
|---|---|
| Kopf | 60 px, Produktkennung, Menü, Suche mit Strg+K und Projektaktionen |
| Navigation | 224 px mit Text oder 72 px mit Symbolen, genau ein aktives Ziel |
| Arbeitsfläche | Projekt, Revision, Aufgabe und ausgewählte Objekte bleiben erkennbar |
| Auswahl und Astra | Rechts typischerweise 340–440 px, bei geringer Breite über Details erreichbar |
| Status | Rund 34 px für Quelle, Bearbeitungszustand und lokale Speicherung |
| Grat | App-Rahmen ohne zweite Systemleiste und ohne doppelte Wortmarke |

Suche, Pfeiltasten, Eingabe, Esc, sichtbarer Tastaturfokus und Rücknahme folgen dem gemeinsamen Verhalten. In Fachansichten Änderungen und Einheiten mit Text kennzeichnen. Beim Wechsel von Perspektive oder Filter die Auswahl erhalten, sofern das Ziel weiterhin sichtbar und zulässig ist.

## Gemeinsame Änderungen

Jedes Modul behält seine eigenen Fachdaten und prüft Änderungen am öffentlichen Vertrag mit der Gesamtkoordination. Vorschläge nennen den betroffenen Datenpunkt, die Quell- und Zielmodule, einen konkreten Beispieldatensatz und den Umgang mit älteren Ständen. Erweiterungen werden zentral abgestimmt und versioniert verteilt. Bestehende Aufträge und lokale Entwürfe müssen weiter eindeutig gelesen oder mit einem verständlichen Hinweis abgewiesen werden.

In dieser Entwicklungsrunde zuerst die Funktionen zusammenhängend implementieren. Anschließend den Build und wenige zentrale Fachfälle prüfen. Die übrigen Abnahmekriterien bleiben für die spätere Produktabnahme dokumentiert.
