# KIONOV.plan und die Fachprodukte

[Übergabeformat vom 17.12.2026](plan-handoff-v1.schema.json) · [Sprachregel für den KI-Agenten vom 21.12.2026](#sprache-für-den-ki-agenten)

Die Gesamtkoordination pflegt die Verträge und Designentscheidungen für PLAN und alle Fachprodukte einschließlich KIONOV.buildingphysics. Der jeweilige Modulthread betreut Fachfunktionen, Datenadapter und Abnahme. Jedes Produkt muss sich ohne benachbartes Repository bauen lassen.

Seit dem 21. Dezember 2026 gelten drei getrennte Wege. Das Auftragsregister verwaltet Fachentwürfe. Die [Bauphysik](#bauphysik) nutzt die PLAN-Analyse. Die [3D-Ansicht](Ansicht3D.md) stellt Daten aus den freigegebenen Quellen dar. Ein Klick in der Ansicht erteilt keine Berechtigung und löst keine Rückgabe aus.

## Von PLAN zum Fachmodul über einen Entwurfsauftrag

1. **Quelle auflösen.** KIONOV.plan führt das Modell. Die lokale Leseschicht prüft den gespeicherten Stand einer Datei im Format 2 und öffnet ihn schreibgeschützt. Die JSON-Übergabe `kionov.plan-handoff/1` beschreibt einen Auftrag zu diesem Stand. Sie enthält eine Referenz auf die Modelldaten. Der Empfänger braucht zusätzlich den entsprechenden freigegebenen Modellstand.
2. **Identität prüfen.** Projekt, Modell, Revision, Prüfwert und Zugriff müssen zur aufgelösten Quelle passen. Für `snapshotHash` gilt das Format `sha256:` gefolgt von 64 kleinen Hexadezimalzeichen. Der von PLAN vereinbarte Snapshot bestimmt den Hash. Ein Dateihash, ein interner Revisionsprüfwert und der Hash einer Modellübergabe können unterschiedliche Inhalte bezeichnen. Werden Kennungen oder Prüfwerte noch nicht geliefert, bleibt die Übergabe offen. Aus Anzeigenamen, Pfaden oder P27 keine Ersatzwerte ableiten.
3. **Auftrag abgrenzen.** `scope` bestimmt die Datenmenge. `focus` ist die Auswahl innerhalb des Kontexts. Für `wholeBuilding` bleiben alle Geschosse und Abhängigkeiten enthalten. Objektkennungen im jeweiligen Modell und in der passenden Revision auflösen. Fehlende, mehrdeutige oder unberechtigte Referenzen sichtbar behandeln.
4. **Fachdaten aufbereiten.** Für Geometrie im gemeinsamen Bezugssystem Meter, lokale XYZ-Achsen und Z nach oben verwenden. Ursprung, Nordrichtung, Transformation und Einheit der Quelle erhalten. Eine 2D-Zeichnung allein begründet weder Höhen noch eine vollständige Fachgeometrie. Millimeter, Quadratmeter und andere Einheiten ausdrücklich umrechnen. Die Darstellung ändert die Geometrie nicht.
5. **Entwurf zurückgeben.** Ein Fachwerkzeug erzeugt einen nachvollziehbaren Vorschlag. Der KI-Agent zeigt Herkunft, betroffene Objekte, Annahmen und offene Angaben. Korrektur, Übernehmen und Rücknahme sind getrennte Handlungen. Freigabe und Publikation sind eigene berechtigte Entscheidungen.

## Zuständigkeiten

Die folgende Tabelle beschreibt die Kennungen von `kionov.plan-handoff/1`. Die Liste der technischen Kennungen bleibt bei einer Produktzusammenführung stabil. PLAN-Stand `e37726a` führt zehn Einträge im lokalen Register. SITE wird separat über die CDE-Ausgabe versorgt. Für die Bauphysik gilt der eigene Datenweg weiter unten.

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
- **STRUCT** führt Tragwerksplanung und FEM, Bewehrungsplanung, Holzbau und Werkplanung, Stahlbau und Geotechnik. Für neue fachliche Arbeiten ist der STRUCT-Thread zuständig. Bestehende Vorgänge mit `rebar` und `timber` behalten ihre Kennungen, Ergebnistypen und Rücknahmebezüge. Nur ein geprüfter Adapter darf diese Aufträge im gemeinsamen Arbeitsplatz öffnen. Der Fachstand von Bewehrung, Anschlüssen und Gründung bleibt vom Tragwerkslauf unterscheidbar. Eine Auswahl filtert die Anzeige. Das Gesamtsystem bleibt gekoppelt.
- **SURVEY, VIEW und COORDINATE** trennen Quelldaten, Registrierung und Anzeige. Relative Geometrie ohne Maßstab bleibt als solche gekennzeichnet. Die Übernahme in PLAN erfordert eine prüfbare Zuordnung.
- **ENERGY, COST und SCHEDULE** referenzieren dieselben Bauteile. Jede Bilanz, Mengenregel und Terminvariante führt ihre eigenen Annahmen und Einheiten. Bei einem Revisionswechsel werden betroffene Ergebnisse als prüfbedürftig markiert.

## Bauphysik

**KIONOV.buildingphysics** ist das koordinierte Fachprodukt für bauphysikalische Untersuchungen, Hülle, Anschlussdetails, Varianten und KlimaHaus. Der bestehende Thread `01a269b5-4988-7993-aa1a-1c7d4b67fade` arbeitet im Repository `KION-OV/buildingphysics` unter `Buildingphysics-Rust`. Maßgeblich für den nativen Weg ist dort `Gemeinsames-Modell.md`.

1. **Eingang.** Die gespeicherte `.kplan` wird mit PlanReader ausgewertet. Alternativ eine bereitgestellte `.bp-plan.json` der passenden Revision öffnen. PLAN projiziert die Eingaben als `KIONOV.plan Studie 1`. Alte Rechenergebnisse dürfen keine aktuelle Berechnung ersetzen.
2. **Identität.** Prüfe den Bezug zum Projekt und das Paar aus `commit.number` und `commit.digest` gegen die gespeicherte Revision. Der PLAN-Auftrag hat einen eigenen `snapshotHash`. Weder der Revisionsprüfwert noch der Name der Studie ersetzt ihn. Fehlt bei einem Altstand ein belastbarer Bezug, bleibt die Ansicht lokal. Die Verknüpfung zu PLAN muss vor einer Rückgabe neu geprüft werden.
3. **Studie und Auswahl.** Fachliche Ergänzungen und Varianten bleiben in `.kionovbp`. Räume, Zonen, Hüllflächen, Öffnungen und Aufbauten werden über ihre Herkunft zugeordnet. Ein Listenindex ist nur innerhalb des aktuellen Zustands gültig. Ein Bauteil kann mehreren Flächen oder Zonen entsprechen. Eine nicht eindeutige Rückzuordnung erfordert eine Auswahl. Die bereits umgerechnete Y-Achse der Studie bleibt erhalten.
4. **Rückweg.** Der vorhandene KlimaHaus-Export erzeugt eine eigene CAD-Projektdatei in JSON oder mit optionalem PlanWriter eine neue `.kplan`. Das Modul prüft Revision, Zuordnung und Konflikte. Die Ansicht überschreibt keine Quelle. Änderungen an der Projektdatei, fachliche Bestätigung und Veröffentlichung sind getrennte Schritte.
5. **Abgrenzung.** ENERGY führt seine eigenen Szenarien. Ein Vergleich mit der Bauphysik setzt identische Quellen, Einheiten, Bauteilzuordnungen, Zeiträume und bekannte Randbedingungen voraus. Anzeigen oder Markieren von Bauteilen überträgt keine Bilanzwerte.

Eine künftige Anbindung an das allgemeine Register benötigt einen eigenen Auftrag mit Umfang, Werkzeug, Ergebnistyp, Rechten und Rücknahmeprüfung. Bis zur abgestimmten Erweiterung des Schemas und beider Programme gibt es dort keine Kennung `buildingphysics`. Der native Weg bleibt unabhängig nutzbar.

## Semantik der Dateien

Das Schema beschreibt drei Formen. Der alleinstehende Auftrag und die Hülle aus `fixtureOnly`, `request` und `expected` entsprechen den bestehenden Beispielen. Das Hüllenformat aus `request` und `result` ist die Vereinbarung für die neue Rückgabe. Der Fachinhalt steht unter `result.payload`. Die Module validieren ihn fachspezifisch. Der Transport und die produktive Unterstützung in PLAN sind separate Integrationsschritte. Die lokale Speicherung als `kionov.fach/1` bleibt davon getrennt.

Die Laufzeit vergleicht `baseRevision` mit `request.revisionId` und `undoRef` mit `request.operationId`. Sie prüft zusätzlich den aktuellen Quellstand und die Rechte. Für dieselbe Operation mit identischem Inhalt darf nur ein Ergebnis übernommen werden. Eine wiederverwendete Vorgangskennung mit abweichenden Daten ist ein Konflikt. Bei einer zwischenzeitlichen Modelländerung die betroffenen Objekte erneut zuordnen und den Vorschlag aktualisieren. Kein stilles Überschreiben.

Die Beispieldaten liegen im jeweiligen Modul unter `beispiele/PLAN-P27.json` und `beispiele/uebergabe.json`. Sie bleiben klar von Projektinformationen getrennt. Rückgaben haben `automaticApproval=false` und `automaticPublication=false`. Sie lösen keine Zustellung aus.

## Einheitliche Bedienung

Maßgeblich ist KIONOV-Design 1.2. Im jeweiligen Modul beschreibt `KIONOV-Design/Standard.md` die Gestaltung und `docs/Anbindung.md` den fachlichen Datenbezug. Die gemeinsame Rust-Oberfläche nutzt die bestehenden Markenwerte, Schriften und Symbole aus dem Repository. Die Fachinhalte gehören in den mittleren Arbeitsbereich. Neue Funktionen nutzen die vorhandene Navigation, Suche und Historie.

| Bereich | Gemeinsames Verhalten |
|---|---|
| Kopf | 60 px, Produktkennung, Menü, Suche mit Strg+K und Projektaktionen |
| Navigation | 224 px mit Text oder 72 px mit Symbolen, genau ein aktives Ziel |
| Arbeitsfläche | Projekt, Revision, Aufgabe und ausgewählte Objekte bleiben erkennbar |
| Auswahl und KI-Agent | Rechts typischerweise 340–440 px, bei geringer Breite über Details erreichbar |
| Status | Rund 34 px für Quelle, Bearbeitungszustand und lokale Speicherung |
| Grat | App-Rahmen ohne zweite Systemleiste und ohne doppelte Wortmarke |

Suche, Pfeiltasten, Eingabe, Esc, sichtbarer Tastaturfokus und Rücknahme folgen dem gemeinsamen Verhalten. In Fachansichten Änderungen und Einheiten mit Text kennzeichnen. Beim Wechsel von Perspektive oder Filter die Auswahl erhalten, sofern das Ziel weiterhin sichtbar und zulässig ist.

## Sprache für den KI-Agenten

Für PLAN, alle Fachmodule und künftige Produkte gilt Abschnitt 8 des Designstandards. Der KI-Agent hat keinen Eigennamen. Schreibe „KI-Agent“, „Agent“ oder benenne die Tätigkeit, etwa „Terminverschiebung prüfen“. Das gilt auch für neue Produktbeschreibungen, Entwicklungsaufträge und Abnahmekriterien.

Jeder Modulthread prüft die Oberfläche einschließlich barrierefreier Beschriftungen, Standardtexte, Hilfen, Anweisungen an das Modell, Antworten, Dokumentation und neu erzeugte Berichte in allen unterstützten Sprachen. Modellbezeichnungen gehören ausschließlich zum Modell. Technische Kennungen, Dateiformate, bestehende Aufträge und historische Nachweise bleiben erhalten.

**Abnahme im Modul.** Einen vorhandenen Auftrag öffnen und einen neuen Vorschlag samt Bericht erzeugen. Die Rolle bleibt auch nach einem Modellwechsel gleich. Der ursprüngliche Auftrag bleibt unverändert. Dokumentiere, welche Ausgaben du geprüft hast.

## Gemeinsame Änderungen

Jedes Modul behält seine eigenen Fachdaten und prüft Änderungen am öffentlichen Vertrag mit der Gesamtkoordination. Vorschläge nennen den betroffenen Datenpunkt, die Quell- und Zielmodule, einen konkreten Beispieldatensatz und den Umgang mit älteren Ständen. Erweiterungen werden zentral abgestimmt und versioniert verteilt. Bestehende Aufträge und lokale Entwürfe müssen weiter eindeutig gelesen oder mit einem verständlichen Hinweis abgewiesen werden.

In dieser Entwicklungsrunde zuerst die Funktionen zusammenhängend implementieren. Anschließend den Build und wenige zentrale Fachfälle prüfen. Die übrigen Abnahmekriterien bleiben für die spätere Produktabnahme dokumentiert.
