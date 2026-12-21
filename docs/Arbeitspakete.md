# Arbeitspakete für KIONOV.survey

Die folgenden Pakete beschreiben den geplanten Ausbau. Ein Paket bleibt offen, bis sein Abnahmekriterium an der integrierten Anwendung geprüft wurde.

## Zuerst umsetzen

Aufnahmen mit Herkunft, Einwilligung und Projektbezug registrieren. Die kontrollierte Rekonstruktion einer Wand mit Öffnung durch alle drei Eingangswege aufbauen. Erst nach Maßkontrolle einen änderbaren BIM-Vorschlag an PLAN übergeben.

## SURVEY-01 · Fotoimport

JPEG-Bildfolge mit Kameradaten, Orientierung, Überlappung und Schärfe auswerten. Zunächst eine relative Rekonstruktion erlauben.

**Abnahme**

Eine geeignete Serie erzeugt registrierte Ansichten. Ohne metrischen Bezug bleibt die Ausgabe relativer Geometrie gekennzeichnet und der maßhaltige Export gesperrt.

**Datenbezug**

PLAN · surveyArea

## SURVEY-02 · Videorundgang

MP4-Beispiel auf Zeitbasis und Dekodierbarkeit prüfen. Schlüsselbilder nach Bewegung, Schärfe und neuer Abdeckung auswählen.

**Abnahme**

Ein Standbildabschnitt erzeugt keine Serie identischer Ansichten. Der Beleg V02 führt zum ursprünglichen Zeitpunkt 01:14, auch bei variabler Bildrate.

**Datenbezug**

PLAN · surveyArea

## SURVEY-03 · Laserscan

Zunächst E57 und XYZ laden, Einheiten und Lage klären, Stationen getrennt halten und einen Ausschnitt auf Originalpunkte zurückführen.

**Abnahme**

Bei drei Teststationen bleiben Überschneidungen identifizierbar. Ein mm/m-Fehler stoppt die Zusammenführung. Eine reduzierte Anzeige verändert die Messwerte der Originalpunkte nicht.

**Datenbezug**

PLAN · surveyArea

## SURVEY-04 · Gemeinsamer Bezug

Bildrekonstruktion und Laserscans über bestätigte Zuordnungen zusammenführen. Anpassungspunkte strikt von unabhängigen Kontrollen trennen.

**Abnahme**

Der kombinierte Lauf protokolliert Restfehler und Kontrollpunkte. Eine wiederverwendete Einpassstrecke zählt nicht als unabhängige Kontrolle.

**Datenbezug**

PLAN · surveyArea

## SURVEY-05 · Der KI-Agent modelliert

Geschoss, Wandflächen und Öffnungen mit Quellen anlegen. Sichtbar fehlende Information als Aufgabe anlegen.

**Abnahme**

Im festgelegten Demonstrationsdatensatz entstehen 18 Kandidaten mit zwei offenen Maßen. W-07 besitzt keine erfundene Dicke. Eine freie Stelle hinter einem Schrank wird nicht zur Tür.

**Datenbezug**

PLAN · surveyArea

## SURVEY-06 · Gezielte Nachaufnahme

Am Objekt Fotoposition und Messauftrag erzeugen. Neuen Beleg zuordnen und nur abhängige Kandidaten aktualisieren.

**Abnahme**

Eine Innenaufnahme mit unabhängiger Kontrolle ergänzt W-07. Gesperrte Kanten und eine manuell verschobene Nachbarwand bleiben erhalten.

**Datenbezug**

PLAN · surveyArea

## SURVEY-07 · Übergabe und Rücknahme

Eine geprüfte Teilmenge in eine PLAN-Arbeitskopie übertragen. IFC-Datei mit Quellmanifest wieder einlesen.

**Abnahme**

Wand und Öffnung sind einzeln editierbar, die Öffnung kennt ihre Wand. Wiederholen erzeugt keine Dublette. Rücknahme entfernt genau den Import und lässt unabhängige Nacharbeit stehen.

**Datenbezug**

PLAN · surveyArea
