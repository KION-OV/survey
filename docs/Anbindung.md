# KIONOV.plan und der KI-Agent in KIONOV.survey

## Im aktuellen Programm

Der lokale Leser öffnet einen gespeicherten Stand im SQLite-Format 2. Die Verbindung ist schreibgeschützt. Header, Schema, Revision und SHA-256-Prüfwerte der Daten werden geprüft. Die Objektverweise müssen mit den Ebenen und den zugehörigen Wänden übereinstimmen. Ein fremdes Format, eine unvollständige Zuordnung oder beschädigte Prüfdaten führen zu einer Fehlermeldung. Der bisher geöffnete Stand bleibt verfügbar.

Je Ebene zeigt die Fachansicht „Bezugspunkte für die Aufnahme“. Als Grundlage für den Abgleich vor Ort dienen die aus PLAN übernommenen Wände und Öffnungen. Die Anzeige macht keine Annahmen zu unbekannten fachlichen Eigenschaften.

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

## Aufträge des KI-Agenten

Die [KI-Verbindung](KI.md) gehört zum Benutzerkonto. Weder der PLAN-Auftrag noch eine geöffnete Projektdatei können den Empfänger eines KI-Auftrags setzen. Wenn du zwischen ChatGPT, einem lokalen Modell und einem eigenen Server wechselst, bleiben die fachlichen Prüfungen und die Rechte für PLAN unverändert. Ohne KI kannst du den Entwurf manuell prüfen und zurückgeben.

1. Für den gewählten Bereich nur zulässige Daten aus dem bestätigten Quellstand lesen. Den Umfang und fehlende Werte sichtbar machen.
2. Einen typisierten Auftrag mit Projekt, Revision, Prüfwert und eindeutiger Vorgangskennung erstellen. Den Auftrag fachlich validieren, bevor ein Werkzeug läuft.
3. Das Werkzeug erzeugt einen Entwurf mit Quellen und Annahmen. Änderungen am Quellstand während des Laufs führen zu einem sichtbaren Konflikt.
4. Betroffene Objekte markieren, die vorgeschlagene Änderung erklären und Korrekturen zulassen. Übernehmen und Rücknahme protokollieren.
5. Nur eine berechtigte Person entscheidet über die Weitergabe. Das Ergebnis muss erneut gegen den Ausgangsstand geprüft werden. Einen identischen Auftrag höchstens einmal anwenden.

## Laufender Stand

[Aufmaß und Ausgabe](Aufmass.md) verwenden den lokal kopierten Adapter src/planauftrag.rs. Bei der Verknüpfung prüft die App den frisch gelesenen PLAN-Stand, den persönlichen Auftrag und die Eindeutigkeit aller Fokuskennungen. Vor der Ausgabe prüft sie Stand, Fokus und Aktivität erneut. Das Register wird ausschließlich gelesen. Die Rückgabe ist eine explizit gespeicherte Datei für den PLAN-Eingang. Der lokale Fingerabdruck der Operation unter .kionov/plan/survey verhindert eine abweichende Wiederverwendung desselben Vorgangs. Empfang, Berechtigungsprüfung, Dublettenschutz und Rücknahme im Zielsystem bleiben Aufgaben von PLAN.

Der Fachinhalt enthält items mit stabiler id, level, target, kind und geom in der angegebenen Reihenfolge, verschachtelte holes mit host, Messbelege und runs mit der jeweiligen 4×4-Transformation nach PLAN, Maßstab, Restfehlern und Aufnahmeprüfwerten. thicknessM ist ohne Nachweis null. Dateipfade werden aus dem Manifest entfernt. Der separate W-07-Test in der Einzelansicht hat keinen räumlichen PLAN-Bezug.

Die [gewählte KI-Verbindung](KI.md) gilt für das räumliche Aufmaß und den [Zeichenarbeitsplatz](Atelier.md). Im Aufmaß kann der Agent Korrekturen, Auswahl, Nachaufnahme, Rekonstruktion und Einpassung vorbereiten. Jede Anwendung erfordert einen eigenen Klick. Im Modellfenster erzeugt der Agent einen ungeprüften Entwurf. Die Ausgabe für ein neues Projekt nutzt eine PLAN-Zeichnung in JSON. Sie umgeht weder die Messprüfung noch den Auftrag für Änderungen an einem bestehenden PLAN-Projekt.

## Aufnahme in die Zeichnung

Der PLAN-Empfänger mit Unterstützung für Objektbezüge unterscheidet Journal und CAD-Übernahme. Für neue Wände den Auftrag ohne Objektfokus anlegen, „Neu anlegen“ wählen und nur geprüfte Wände mit positiver Dicke und belegten Fenstern oder bodenbündigen Türen gemeinsam ausgeben. Die gemessene Vorderkante beginnt auf Geschosshöhe mit höchstens 1 mm Differenz. Die Wandachse liegt um die halbe Dicke in positiver lokaler Y-Richtung versetzt. Der Geschossname muss eindeutig sein. Decken, unspezifische Öffnungen und unbekannte Dicken bleiben in SURVEY zur Prüfung. Eine veränderliche BIM-10-Profilwand lässt sich über diesen Weg nicht durch eine gerade Wand ersetzen.

Die lokale Rücknahme in SURVEY betrifft den Arbeitsentwurf. Für bereits übernommene CAD-Elemente den zugehörigen Journalvorgang in PLAN verwenden. Das Exportieren einer Datei löst keine Änderung der Zeichnung aus.

Für Korrekturen die bestehende Wand ausdrücklich im selben Geschoss wählen. Das Feld `items[].target` enthält den Wandtoken. `holes[].target` ist optional und verweist ausschließlich auf ein vorhandenes Fenster oder eine Tür desselben Typs an dieser Wand. `host` bleibt die SURVEY-Kennung der Wand. Fehlt der Öffnungstoken, entsteht ein neues Objekt. Nicht genannte Öffnungen behält PLAN an ihrer Station. Bei Konflikten den Entwurf vor der Übernahme anpassen.

Die Vorschau zeigt Messrichtung, PLAN-Richtung und Mittelachse. „Achse mit Gegenfläche wenden“ setzt den Start auf das andere Ende der gegenüberliegenden Oberfläche und dreht um 180°. Der neue linke Rand ist Wandlänge minus bisherigem Rand minus Öffnungsbreite. Die Mittelachse bleibt ortsfest. Die Wendung wird in `proof.reversed` dokumentiert. Die Bestätigung der Öffnungen und die Maßprüfung müssen erneuert werden. Gegenläufige und senkrechte Zielachsen sperren die Übergabe.

`controlResidualsM` dokumentiert die Differenzen zu den separat gemessenen Abmessungen. Die Registrierung in `runs` enthält die unabhängigen Punktfehler. `previousBase` kennzeichnet die Neuzuordnung eines früheren Projektstands. Der Export enthält weiterhin den aktuellen Auftrag und den zugehörigen Prüfwert.

## PLAN-Geschosse und Höhenbezug

SURVEY liest die Ebenennamen, den EG-Bezug und die Platten aus dem Projektkopf von Format 2. Die Oberkante Fertigfußboden des Bezugsgeschosses liegt bei `datum.offset`. Ohne eigenen Versatz gilt gemäß PLAN Projektnull. Ein Schritt nach oben addiert die lichte Höhe unten sowie Plattendicke und Bodenaufbau oben. Nach unten gilt dieselbe Differenz mit umgekehrtem Vorzeichen. Fehlt ein benötigtes Maß, bleibt die abhängige Höhe offen. Eine Einzelzeichnung ohne Haus verwendet wie der PLAN-Empfänger EG auf Projektnull. Zusätzliche Arbeitsebenen sind Orientierungshilfen und keine Zielgeschosse.

Der Grundriss zeigt Plattenumrisse, Dachplatte und die Treppenöffnungen der jeweils oberen Platte. Bei vorhandener Objektliste stammen die dauerhaften Kennungen für Geschoss, Tragplatte, Bodenaufbau und Dachplatte aus `other`. Der Slot dient nur der Zuordnung. Ältere Quellen ohne diese Liste erhalten keine erfundenen Tokens. Widersprüchliche Zuordnungen sperren die PLAN-Ausgabe.

`levelReference` im PLAN-Entwurf enthält den Geschossbezug und bei Wänden die Abweichungen des eingepassten und bearbeiteten Fußpunkts in Metern. Bei mehr als 1 mm Differenz im Entwurf, fehlendem Höhenbezug oder Überschreitung der bekannten lichten Höhe bleibt die Übergabe gesperrt. Weicht die ursprüngliche Messung stärker ab, ist die Korrektur unter Kantenprüfung zu belegen. Die Anwendung verschiebt weder die Messpunkte noch eine Wand automatisch. Für die CAD-Übernahme gelten die im Auftrag gewählten Wandtoken oder unveränderten BUILDINGSTOREY-Token aus `other`. SURVEY erkennt weiterhin ältere Aufträge mit eindeutigen Geschossnamen. Für den aktuellen PLAN-Empfänger den Auftrag mit dem dauerhaften Token ausstellen. Der Geschossfokus gilt auch für neue Wände im gewählten Geschoss. Ein Objektfokus erlaubt nur das ausdrücklich verknüpfte Zielobjekt. Eine nicht auflösbare Kennung oder ein mehrdeutiger Name sperrt die Zuordnung. SURVEY leitet keine Kennung aus der Geschossnummer ab. Die Prüfung betrifft nur die PLAN-Rückgabe.

### Messnachweise im Entwurf

In survey.candidates enthalten die Messläufe unter `runs` je Station in `registration` die Punktabweichungen, getrennte `fitSummary` und `checkSummary` sowie optionale `distances` mit Endpunkten und signierter Längendifferenz. Jedes übergebene Bauteil enthält `measurementReport` mit Kontrollkennungen, Toleranz, Modellmaßen, Feldmaßen und Abweichungen in Metern. Öffnungen führen zusätzlich `controlResidualsM` in der Reihenfolge Abstand vom gewählten Ende, Brüstung, Breite und Höhe. Maßkontrollen bleiben vom PLAN-Zielbezug getrennt. Der lesbare Messbericht liegt lokal neben der Rückgabe.
