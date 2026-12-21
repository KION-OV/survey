# KIONOV.survey · Agentengesteuertes Scan-to-BIM

[Start](../README.md) · [PLAN und KI-Agent](Anbindung.md) · [Ansichten](Design.md) · [Übergabe](../beispiele/uebergabe.json) · [Arbeitspakete](Arbeitspakete.md) · [Vertiefung](Vertiefung.md)

Interner Entwicklungsentwurf · 17.12.2026 · Die Bilder zeigen beabsichtigte Arbeitsschritte mit Beispieldaten.

> Dieses Dokument beschreibt das Produktziel. Den heute ausführbaren Umfang und die Grenzen der Entwicklungsversion zeigt die [Startanleitung](../README.md).

## Ziel und Nutzer

Der KI-Agent übernimmt die Rekonstruktion vom offenen Aufnahmeordner bis zu editierbaren BIM-Bauteilen. Die Person steuert den Bearbeitungsbereich, korrigiert einzelne Kanten und entscheidet, welche Elemente in das Bestandsmodell gelangen. Foto, Video und Laserscan funktionieren einzeln und kombiniert.

Ein Aufmaßteam nimmt vor Ort auf. Bestandserfassende legen Koordinaten und Kontrollmaße fest. Modellierende prüfen die Bauteile in SURVEY oder PLAN. Wer eine Quelle nicht sehen darf, erhält nur die erlaubte Modellansicht.

## Entwurfsansicht

![Der Altbau geht von farbigen Laserpunkten in ein BIM-Modell über. Bei W-07 fehlt die Innenseite. Fotos, Videos und drei Scanpositionen sind zugeordnet.](Bilder/KIONOV.survey.webp)

## Erste fachlich nutzbare Version

Lokaler Desktop-Prototyp für ein Geschoss mit geraden, auch nicht rechtwinkligen Wänden, horizontalen Geschossflächen und rechteckigen Öffnungen. Drei getrennte Importwege, gemeinsamer Bezug, Messkontrolle, kontrollierte Übertragung nach PLAN und ein explizit geprüftes IFC-Teilprofil gehören in den Pilot. Unsichere Teile bleiben als Flächen oder Kandidaten sichtbar.

## Daten aus KIONOV.plan

### Übernehmen

Projekt, Grundstück, Vermessungsbezug, Geschosse, vorhandene Räume, Bauteile, Bestandsgrenzen und gesperrte Kanten. Bei einem neuen Aufmaß genügt ein leeres PLAN-Projekt mit vorläufigem Bezug.

### Fachdaten ergänzen

Fotos, Videos, Laserscans und Feldmaße ergänzen das PLAN-Projekt. SURVEY registriert sie, rekonstruiert den Bestand und führt die Messbelege.

### Neue PLAN-Revision prüfen

Fixierte Geometrie schützen. Ein veränderter Ursprung verlangt eine neue Einpassung und unabhängige Kontrolle vor einer metrischen Übernahme.

### An PLAN zurückgeben

Bearbeitbare Bauteile und Beziehungen mit Messherkunft, offenen Maßen, Korrekturen und stabiler ID-Zuordnung.

Der Einstieg bindet surveyArea an die PLAN-Revision. Die aktive Auswahl (W-07, EG) ist der Startpunkt der Ansicht. Den inhaltlichen Umfang legt der Fachauftrag fest. Der Quelldatensatz bleibt unverändert. Eine bestätigte Rückgabe erzeugt eine eigene PLAN-Operation.

## Gemeinsame Arbeit mit dem KI-Agenten

> Modelliere den Südflügel aus allen Aufnahmen. Lass unsichere Maße offen.

Auf „Modelliere den Südflügel“ erstellt der Agent einen Arbeitsplan, wählt scharfe, überlappende Aufnahmen, berechnet Kameralagen und Scanbezüge mit Fachwerkzeugen und erzeugt Bauteilkandidaten. Der KI-Agent schaltet selbst zwischen Quellansicht, Überlagerung und Schnitt, zeigt bei W-07 die fehlende Innenfläche und formuliert einen konkreten Nachmessauftrag. Nur abhängige Flächen werden neu berechnet.

### Korrektur im laufenden Auftrag

Die Nutzerin zieht eine Laibung im Schnitt nach und fixiert sie. Der KI-Agent berücksichtigt diese Sperre bei der zweiten Aufnahme. Widerspricht das neue Messfeld der Fixierung, zeigt er beide Befunde und bittet um Entscheidung. Rücknahme des letzten Laufs erhält die fixierte Kante.

### Arbeitsstände und Entscheidungsrechte

Quelle geprüft → relativ rekonstruiert → metrisch referenziert → eingepasst → Bauteil vorgeschlagen → kontrolliert → übernommen. Ein Bauteil kann an der Außenseite gemessen und in der Dicke zugleich unbekannt sein. Qualitätszustände je Eigenschaft speichern.

Auswahl und Vorschau funktionieren auch per Tastatur und ohne Sprachdienst. Der KI-Agent meldet den Abschluss erst nach Rückgabe des Fachwerkzeugs. Abbruch, Konflikt, Fehler und gesperrte Ausgabe sind getrennte Zustände. Für Rechte, Freigaben, Rücknahme und Modellwechsel gilt der [gemeinsame Vertrag](Anbindung.md).

## Fachobjekte und Schnittstellen

| Objekt | Vorgeschlagene Felder |
|---|---|
| Capture | id, hash, modality, localRef, camera, timeBase, units, consentScope |
| Observation | captureId, framePTS, pixelRegion, station, pointRange, calibrationId |
| Registration | id, sourceFrames, transform, scaleStatus, fitRefs, holdoutRefs, residuals |
| Candidate | id, class, host, geometry, propertyEvidence, unknowns, locks, revision |
| Check | feature, independentRef, expected, actual, residual, tolerance, status |
| Transfer | targetRev, idMap, accepted, pending, sourceManifestHash, operationId |

ingest → reconstruct → align → segment → proposeElements → checkAgainstHoldouts → commitSelection. Jeder Schritt liefert einen lokalen, wieder aufnehmbaren Auftrag mit Eingabehash und Quellenverweisen. PLAN erhält die ausgewählten Bauteile mit stabilen Kennungen. Das externe IFC-Paket erhält zusätzlich ein separates Quellenverzeichnis ohne private Rohdateien.

## Umsetzungsreihenfolge und Abnahme

### SURVEY-01 · Fotoimport

JPEG-Bildfolge mit Kameradaten, Orientierung, Überlappung und Schärfe auswerten. Zunächst eine relative Rekonstruktion erlauben.

**Abnahmetest**

Eine geeignete Serie erzeugt registrierte Ansichten. Ohne metrischen Bezug bleibt die Ausgabe relativer Geometrie gekennzeichnet und der maßhaltige Export gesperrt.

### SURVEY-02 · Videorundgang

MP4-Beispiel auf Zeitbasis und Dekodierbarkeit prüfen. Schlüsselbilder nach Bewegung, Schärfe und neuer Abdeckung auswählen.

**Abnahmetest**

Ein Standbildabschnitt erzeugt keine Serie identischer Ansichten. Der Beleg V02 führt zum ursprünglichen Zeitpunkt 01:14, auch bei variabler Bildrate.

### SURVEY-03 · Laserscan

Zunächst E57 und XYZ laden, Einheiten und Lage klären, Stationen getrennt halten und einen Ausschnitt auf Originalpunkte zurückführen.

**Abnahmetest**

Bei drei Teststationen bleiben Überschneidungen identifizierbar. Ein mm/m-Fehler stoppt die Zusammenführung. Eine reduzierte Anzeige verändert die Messwerte der Originalpunkte nicht.

### SURVEY-04 · Gemeinsamer Bezug

Bildrekonstruktion und Laserscans über bestätigte Zuordnungen zusammenführen. Anpassungspunkte strikt von unabhängigen Kontrollen trennen.

**Abnahmetest**

Der kombinierte Lauf protokolliert Restfehler und Kontrollpunkte. Eine wiederverwendete Einpassstrecke zählt nicht als unabhängige Kontrolle.

### SURVEY-05 · Der KI-Agent modelliert

Geschoss, Wandflächen und Öffnungen mit Quellen anlegen. Sichtbar fehlende Information als Aufgabe anlegen.

**Abnahmetest**

Im festgelegten Demonstrationsdatensatz entstehen 18 Kandidaten mit zwei offenen Maßen. W-07 besitzt keine erfundene Dicke. Eine freie Stelle hinter einem Schrank wird nicht zur Tür.

### SURVEY-06 · Gezielte Nachaufnahme

Am Objekt Fotoposition und Messauftrag erzeugen. Neuen Beleg zuordnen und nur abhängige Kandidaten aktualisieren.

**Abnahmetest**

Eine Innenaufnahme mit unabhängiger Kontrolle ergänzt W-07. Gesperrte Kanten und eine manuell verschobene Nachbarwand bleiben erhalten.

### SURVEY-07 · Übergabe und Rücknahme

Eine geprüfte Teilmenge in eine PLAN-Arbeitskopie übertragen. IFC-Datei mit Quellmanifest wieder einlesen.

**Abnahmetest**

Wand und Öffnung sind einzeln editierbar, die Öffnung kennt ihre Wand. Wiederholen erzeugt keine Dublette. Rücknahme entfernt genau den Import und lässt unabhängige Nacharbeit stehen.

## Ansichten und Agentenaufträge

Die Bilder sind Zielbilder. Der erste Lieferumfang ist oben abgegrenzt. Auch spätere Funktionen sind hier visualisiert.

### [Scan-to-BIM](Bilder/KIONOV.survey.webp)

**Außenwand W-07** · Altbau · Erdgeschoss · Rückfrage

> Modelliere den Südflügel aus allen Aufnahmen. Lass unsichere Maße offen.

Ich habe Fotos, Videos und Laserscans eingepasst und 18 Bauteile angelegt. Von W‑07 fehlt die Innenseite. Kannst du die Tiefe der Fensterlaibung messen?

Nächste Handlung im Entwurf ist „Messstelle zeigen“.

### [Videobilder](Bilder/KIONOV.survey-quellen.webp)

**Video V02** · Südflügel · Außen · Auswahl

> Wähle die scharfen Bilder aus und verbinde sie mit dem Scan der Fassade.

Ich habe 42 Schlüsselbilder vorgeschlagen und die Fensterreihe mit Station S03 abgeglichen. Der Blick hinter das Vordach fehlt noch.

Nächste Handlung im Entwurf ist „Abdeckung prüfen“.

### [Maßkontrolle](Bilder/KIONOV.survey-kontrolle.webp)

**Kontrollpunkt K-04** · Altbau · Raum 0.02 · Abweichung

> Prüfe den Grundriss nur mit den unabhängigen Kontrollmaßen.

Ich habe vier Strecken geprüft. K-04 liegt 18 mm über dem Modellmaß. Die Projektgrenze beträgt hier 10 mm. Die betroffene Wand bleibt zur Prüfung offen.

Nächste Handlung im Entwurf ist „Messung öffnen“.

## Pilot und Ausbau

**Im Pilot messen**

Erfassungszeit plus Korrekturzeit je geprüftem Raum, Anteil richtig erkannter Öffnungen, unabhängige Maßabweichungen, fälschlich als gesichert ausgegebene Eigenschaften und erhaltene manuelle Korrekturen. Getrennt nach Aufnahmeart messen.

**Grenzen**

Keine aus Einzelbildern erfundene metrische Genauigkeit, keine automatische Erkennung verdeckter Schichtaufbauten und keine Gleichsetzung einer visualisierten Punktwolke mit einem geprüften Gebäudemodell.

**Weitere Entwicklung**

Für weitere Gebäude zuerst Treppen, geneigte Dächer, uneinheitliche Wandstärken und geschossübergreifende Registrierung getrennt validieren. Die Aufnahmehilfe vor Ort kann anschließend fehlende Blickwinkel während des Rundgangs anzeigen.
