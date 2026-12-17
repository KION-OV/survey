# Einzelansicht einer Wand mit Öffnung

Für mehrere Bauteile, räumliche Rekonstruktion und echte PLAN-Aufträge den [räumlichen Arbeitsablauf](Aufmass.md) verwenden. Die folgenden Grenzen gelten für die separat wählbare Einzelansicht.

Der Pilot bearbeitet genau eine senkrechte, rechteckige Wand in einem lokalen Koordinatensystem. Die erste geeignete Ansicht muss frontal sein und die Wand genau bis an die Bildgrenzen zeigen. Die Blickrichtung und die linke Seite müssen für die Scanansicht passen. Bei perspektivischer Verkürzung, geneigten Wänden oder fehlenden Rändern die Ausgabe verwerfen. Ein bestandener Höhenvergleich belegt nur diese Strecke.

## Lokale Werkzeuge

Zum Start der App und für den Prüfplan genügt Rust. Für den Wandpiloten Python 3.12 in einer eigenen Umgebung verwenden. Unter Windows zum Beispiel mit uv im Repository ausführen.

```powershell
$ort = Join-Path $env:LOCALAPPDATA 'KionovSurvey\tools312'
uv venv --python 3.12 $ort
$env:SURVEY_PYTHON = Join-Path $ort 'Scripts\python.exe'
uv pip install --python $env:SURVEY_PYTHON -r requirements.txt
```

Der Windows-Build findet diese Umgebung auch ohne gesetzte Variable. pye57 ist in requirements.txt enthalten. Der eingebettete Python-Code läuft lokal. Auf anderen Plattformen SURVEY_PYTHON auf den Interpreter setzen. Dateiauswahl und Ausgabeordner des Piloten verwenden den Windows-Dialog.

## Ablauf

1. Für ein reales Projekt zuerst .kplan öffnen. Im Beispiel P27 ausschließlich Testaufnahmen verwenden. JPEG, MP4, XYZ oder E57 ins Fenster ziehen. Ein Ordner erfasst nur seine oberste Ebene. Die Auswahl ersetzt vorherige Aufnahmen. Unter „Nachaufnahme ergänzen“ weitere Belege hinzufügen. Die Dateien vor dem Start prüfen.
2. Herkunft und Einwilligung eintragen. XYZ enthält X Y Z als drei durch Leerzeichen getrennte Spalten mit Punkt als Dezimalzeichen, Z nach oben, eine vorab zugeschnittene Wand je Datei. Meter oder Millimeter wählen. E57 verwendet metrische kartesische Stationen mit gespeicherter Transformation.
3. „Mit Astra auswerten“ starten. Unter „Quellen und Zuordnung“ stehen SHA-256, verfügbare EXIF-Daten, Schärfe und Registrierungsbefunde oder Stationsdaten. Videobelege speichern PTS, Zeitbasis und Sekunden ab dem ersten Bild. „Ergebnis verwerfen“ verwirft die Antwort, der laufende Prozess kann noch zu Ende rechnen.
4. Maßstab über die gesamte Wandbreite oder die Scanbreite festlegen. Einpassung benennen und die gemeinsamen Ränder bestätigen. Geschoss und Wandkennung wählen. Für den Testauftrag W-07 und EG verwenden. Die grüne Kontur korrigieren. Die vier Werte beziehen sich auf die Wandbreite, auch die vertikalen. Nur belegte Öffnungen bestätigen. Die Fixierung schützt diese Werte bei einer Nachaufnahme. Die Wanddicke an der Laibung messen oder offen lassen.
5. Die Höhe unabhängig messen. Eine andere Kontrollkennung, Protokoll und Toleranz angeben. Astra nennt fehlende Angaben. Die Person verantwortet die tatsächliche Unabhängigkeit. Vorschlag übernehmen, mit Strg+Z zurücknehmen oder korrigieren und erneut übernehmen. Strg+S speichert den lokalen Arbeitsstand einschließlich Pfaden, Belegen und Vorschaubild bis 32 MiB. Nur vertrauenswürdige Entwürfe öffnen.
6. In einem freien Ordner den lokalen IFC4-Entwurf mit Quellen.json oder die P27-Testrückgabe speichern. Die App prüft die Originale erneut. Die IFC-Ausgabe braucht eine gemessene Dicke. Ihr Ursprung liegt links unten an der Wand. Die Öffnung ist über IfcRelVoidsElement zugeordnet. Vor dem Schreiben wird die IFC-Darstellung im Speicher wieder eingelesen. Eine Rücknahme im Arbeitsstand löscht keine ausgegebenen Dateien.

## Reichweite der Arbeitspakete

- **01 und 02** nutzen ORB-Merkmale und robuste Homografien auf einer Ebene. Der Abdeckungswert beschreibt die Fläche der passenden Merkmale. Schärfe und Bewegung sind Heuristiken. Das Video wird dekodiert und höchstens alle 0,4 s ausgewertet. Maximal 800 Bildbelege pro Lauf einplanen. Keine räumliche Kamerabahn oder dichte Tiefenschätzung.
- **03 und 04** projizieren die zugeschnittenen Stationen entlang der horizontalen Hauptachse. Der Pilot vergleicht Breite und Höhe mit einer Vorprüfung von 5 cm und verlangt die Bestätigung der gemeinsamen Grenzen. Originalpunkte bleiben in der Quelle. Keine freie Mehrstationsregistrierung, räumliche Passpunktoptimierung oder unabhängige Lagekontrolle.
- **05 und 06** schlagen eine rechteckige Kontur vor. Eine Lücke kann auch eine Verdeckung sein. Nachaufnahmen berechnen den einen Wandbereich neu. Der vollständige Gebäudefall mit 18 Kandidaten und getrennten Abhängigkeiten bleibt offen.
- **07** liefert lokale IFC-Geometrie und den vertraglichen Testfall. Produktive PLAN-Aufträge brauchen die bestätigte Modellkennung, den Snapshot, Berechtigungen und die Transformation ins PLAN-System. Eine Übernahme mit Dublettenschutz und Rücknahme in PLAN erfordert den dortigen Empfänger. Keine Freigabe und kein Versand.

Der Test `lokaler_pilot` benötigt SURVEY_PYTHON. Er erzeugt JPEGs, Video und eine XYZ-Station temporär. Er prüft die getrennten Eingänge, Kombination, Übergabeschema und IFC-Beziehung. E57 und reale Feldmessungen sind davon ausgenommen.
