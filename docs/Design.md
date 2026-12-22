# KIONOV.survey · Design

[Zurück zur Anwendung](../README.md) · [Produktanforderungen](Produkt.md) · [App-Standard](../KIONOV-Design/Standard.md)

Für die lokale Galerie nach dem Klonen [Design.html](Design.html) im Browser öffnen. Mit Pfeil links und rechts durch die Ansichten gehen. Esc führt zum Start. Ein Klick ins Bild öffnet die Originalgröße.

## Programmsymbol

<img src="../assets/KIONOV.survey.png" width="64" height="64" alt="KIONOV.survey mit Scanrahmen und Messpunkt">

Du erkennst SURVEY in der Taskleiste am bernsteinfarbenen Scanrahmen mit Messpunkt auf dem K. Das [Windows-Symbol](../assets/KIONOV.survey.ico) enthält 18 Größen von 16 bis 256 Pixeln. Die Wortmarke im Arbeitsbereich bleibt unverändert.

## Aus der laufenden Anwendung

Diese Bilder stammen aus dem Windows-Build. Die Größen bezeichnen logische Fenstermaße. Je nach Skalierung des Bildschirms hat die PNG-Datei mehr Pixel.

### 3D-Modell

Das frei gezeichnete Atelierhaus in der gemeinsamen 3D-Ansicht. Wähle eine Wand oder Öffnung und wechsle zur Kontrolle in den Schnitt.

![Atelierhaus](Atelierhaus.webp)

### Fachansicht

Fenster F120 ist im ersten Obergeschoss gewählt. In der Fachansicht stehen Griffe an der Öffnung und am Dach zur Verfügung.

![Fachansicht](Atelierhaus-Fachansicht.webp)

### PLAN in 3D

Das PLAN-Beispiel Campus Lindenhof. Die ausgewählte Wand ist dem Erdgeschoss zugeordnet. Die Quelldatei bleibt schreibgeschützt.

![PLAN in 3D](Campus-Lindenhof.webp)

### Arbeitsplatz

Frühere Ansicht des Atelierhauses mit dem seitlichen Bereich für den KI-Agenten. Die Fachansicht mit Bearbeitungsgriffen und Perspektive bleibt verfügbar.

![Arbeitsplatz](Arbeitsplatz.png)

### KI einrichten

Beim ersten Start kannst du ChatGPT, einen lokalen Dienst, einen Modellserver oder die Arbeit ohne KI wählen. Hier hat SURVEY die ChatGPT-Anmeldung bereits erkannt.

[Zur Einrichtung](KI.md)

![KI einrichten](Einrichtung.png)

### 1280 × 720

Im Grundriss siehst du die Wände, Öffnungen und Außenmaße des Beispielhauses. Rechts oben kannst du die Eigenschaften oder den Agenten einblenden.

![1280 × 720](Kompakt.png)

### 720 × 620

Über „Bereiche“ erreichst du die Navigation. „Daten“ und „Agent“ öffnen die Seitenleiste auch bei geringer Fensterbreite.

![720 × 620](Schmal.png)

### Grat-Modus

Der Grat-Modus zeigt die 3D-Ansicht mit den Werkzeugen und dem kurzen Modultitel.

![Grat-Modus](Grat.png)

## Geplante Arbeitsabläufe

Die folgenden Ansichten sind Designvorlagen für die weitere Entwicklung. Daten und dargestellte Agentenaktionen sind Beispiele.

### Scan-to-BIM

Der Altbau geht von farbigen Laserpunkten in ein BIM-Modell über. Bei W-07 fehlt die Innenseite. Fotos, Videos und drei Scanpositionen sind zugeordnet.

![Scan-to-BIM](Bilder/KIONOV.survey.webp)

### Videobilder

Videorundgang auswerten · Ich habe 42 Schlüsselbilder vorgeschlagen und die Fensterreihe mit Station S03 abgeglichen. Der Blick hinter das Vordach fehlt noch.

![Videobilder](Bilder/KIONOV.survey-quellen.webp)

### Maßkontrolle

Modell und Messpunkte · Ich habe vier Strecken geprüft. K-04 liegt 18 mm über dem Modellmaß. Die Projektgrenze beträgt hier 10 mm. Die betroffene Wand bleibt zur Prüfung offen.

![Maßkontrolle](Bilder/KIONOV.survey-kontrolle.webp)
