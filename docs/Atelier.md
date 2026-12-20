# Vom Aufnahmeordner zur bearbeitbaren Zeichnung

SURVEY startet mit einem eigenen Aufmaß. Eine **Studie** ist ein bearbeitbarer Vorschlag. Das [räumliche Aufmaß](Aufmass.md) bleibt der Weg für registrierte Messläufe, unabhängige Kontrollen, IFC und die Rückgabe zu einem bestehenden PLAN-Auftrag.

## Erste Zeichnung

1. Öffne **Datei → Neues Aufmaß**. Unter **Eigenschaften** kannst du Projekt, Adresse, Geschosse und Höhen selbst eintragen. Im Grundriss wählst du mit V ein Bauteil. W setzt Wände, T Türen, F Fenster und M misst Strecken. Pos1 passt das Modell ein. Die rechte Maustaste am Bauteil übernimmt den Bezug für Astra.
2. Ziehe JPEG, PNG oder Videos auf die Zeichenfläche oder wähle unter **Agent** die Anhänge. Bei einem Video kannst du Anfang, Ende und Bildzahl bestimmen. Die Anwendung sucht über den gewählten Zeitraum scharfe Einzelbilder. Sie sendet keine Tonspur. Pro Auftrag sind insgesamt bis zu 48 Quellbilder möglich. Halte unabhängige Varianten in eigenen Aufmaßen.
3. Beschreibe dein Ziel. Beispielsweise „Zeichne die Ebenen der Grundrisse übereinander. Prüfe die Treppe anhand des Schnitts und markiere fehlende Maße.“ Unter **Bezug** siehst du die Auswahl. **Alles** bezieht den Auftrag auf das gesamte Modell. Erst **Senden** startet die Auswertung.
4. Mit **3D prüfen** erhält Astra bei einem vorhandenen Modell zusätzlich drei aus der Zeichnung berechnete Ansichten. Bei registrierten Originalen zeichnet SURVEY die Modellkanten auf bis zu sechs Kontrollkopien der im Auftrag enthaltenen Bilder. Tür- und Fensterkanten sind pink, Wände türkis und Treppenläufe violett. Orange zeigt die Abweichung von Kontrollpunkten. Die Originale bleiben unverändert. Eine einzelne Projektion belegt nur die gewählte Ebene. Bei der ersten Rekonstruktion aus Anhängen kann nach dem ersten Vorschlag eine zweite Prüfung folgen. Die Voransicht bleibt vom gespeicherten Stand getrennt. Du kannst abbrechen, einzelne Änderungen aufsuchen, einen Folgeauftrag stellen, den Entwurf übernehmen oder verwerfen.
5. Mit **Strg+S** als `.survey.json` speichern. Beim nächsten Speichern prüft SURVEY die vorhandene Datei. Bei einer zwischenzeitlichen Änderung bleibt nur das Speichern als Kopie möglich. Vorherige Stände liegen neben dem Projekt unter `SURVEY-Verlauf`. Strg+Z und Strg+Y bearbeiten den lokalen Verlauf der Sitzung.
6. Zum Weiterarbeiten das Aufmaß mit **Strg+O** öffnen. **3D-Prüfung vorbereiten** sucht die früheren Originale anhand ihrer Prüfsummen und füllt den Auftrag vor. Du kannst die Auswahl ändern. Für ein neues Projekt beginnt ein eigenes Gespräch.

### Quellen wiederfinden

Das Aufmaß enthält Dateinamen, SHA-256-Prüfsummen und bei Videos Zeitpunkte. Die Originaldateien bleiben separat. Für einen transportablen Stand neben der Projektdatei den Unterordner `Belege` mit unveränderten Dateinamen und Inhalten anlegen. Über **Original** lässt sich auch ein anderer Ordner wählen.

Für ein fotografiertes Blatt mindestens vier gut verteilte Passpunkte setzen. Die Entzerrung bezieht sich auf die eine Ebene des Blattes oder der Fassade. Weitere, gesondert markierte Kontrollpunkte dienen ausschließlich der Kontrolle. Die Abweichung im Bildvergleich bewertet die Übereinstimmung mit der Darstellung. Für die Abnahme sind unabhängige Feldmaße nötig. Bei starker Perspektive, Verdeckung oder nicht planaren Flächen andere Ansichten ergänzen.

## ChatGPT und Internet

Der Agent rechts verwendet die installierte Codex CLI mit **ChatGPT-Anmeldung** und `gpt-6.3-astra` mit `high`. Im Modellmenü kannst du den Login prüfen und die Anmeldung starten. Erforderlich sind die CLI, ein für das Modell freigeschaltetes Konto und eine Verbindung zu OpenAI. Die App sucht die native Codex-Datei im üblichen npm-Verzeichnis unter Windows und im Suchpfad. `SURVEY_CODEX_EXE` kann direkt auf die ausführbare Datei zeigen. Keine Zugangsdaten in Aufträge oder Entwürfe schreiben.

**Senden** übermittelt den Auftrag, Modell, Gesprächskontext, ausgewählte Originalbilder bzw. Videoframes und gegebenenfalls Renderings über das eigene Konto an OpenAI. Prüfe deine Berechtigung vor dem Senden. Das Abschalten von **Internet** deaktiviert Websuche und neue Kartenabfragen. Der ChatGPT-Aufruf selbst benötigt weiterhin das Netz. Rein manuelles Zeichnen, die Anzeige bereits gespeicherter Karten und die Dateiprüfung funktionieren offline. Die lokale Modellanbindung in **Aufnahmen** bleibt separat.

Für Video und die Höhenraster braucht SURVEY eine lokale Python-Umgebung mit NumPy, OpenCV und Pillow. Setze bei Bedarf `SURVEY_PYTHON` auf deren Python-Programm. Die [Einrichtung für Punktwolken](Aufmass.md) nennt die zusätzlichen Bibliotheken für das räumliche Aufmaß.

## Adresse, Umriss und Dach

- Wähle **Lage**. Gib Straße, vollständige Hausnummer und Gemeinde ein. Auch „Gemeinde, Straße Hausnummer“ ist möglich. **Adresse übernehmen** speichert sie im Arbeitsstand. **Karten und Höhen → Karten abrufen · ohne ChatGPT** fragt ausschließlich öffentliche Geodienste ab. Vor der Übernahme ist der neue Stand eine Vorschau.
- Die direkte amtliche Abfrage deckt Südtirol ab. Sie gleicht die [Hausnummern](https://data.civis.bz.it/de/dataset/numeri-civici) ab, lädt über die [Geodienste des Landes](https://natur-raum.provinz.bz.it/de/geodienste-nutzen) Gebäudeumrisse, Gelände und [Oberflächenraster](https://data.civis.bz.it/it/dataset/modello-digitale-della-superficie-dsm-05m). Der Adressdienst erhält Gemeinde, Hausnummer und Straßensuche. Raster- und Kartendienste erhalten den relevanten Ortsausschnitt. Zur unabhängigen Ansicht dienen Daten von [© OpenStreetMap-Mitwirkenden](https://www.openstreetmap.org/copyright) über Overpass oder [OpenFreeMap](https://openfreemap.org/) und [© OpenMapTiles](https://www.openmaptiles.org/). Kachelobjekte können vereinfacht sein. Außerhalb der amtlichen Abdeckung bleibt die Adresse nutzbar. Die Websuche hängt von der Sitzung und den öffentlich auffindbaren Quellen ab.
- Prüfe den Gebäudeumriss ausdrücklich. Die Hausnummer kann vor dem Eingang liegen. In der Karte ist X nach Osten und Y nach Süden positiv. Der Ursprung liegt am Hausnummernpunkt. Meterprojekte behalten Faktor 1. Bei relativen Modellen betrifft der Faktor nur die Anzeige. Die Karte gibt keinen metrischen Export frei.
- **Teil einpassen** verschiebt und dreht die gewählten Ecken aller Ebenen gemeinsam. Nutze tatsächlich identifizierbare Eckpaare und markiere zusätzliche Kontrollpaare separat. Nur Passpaare bestimmen die starre Transformation. Anschlusswände an der Auswahlgrenze können ihre Länge ändern. Vor der Übernahme prüft SURVEY die Geometrie und die geschützten Bezüge.
- **Oberflächenhöhen** zeigt die Differenz zwischen Oberfläche und Gelände. **Dachvergleich** benötigt getrennte Gelände- und Oberflächenwerte und ein zugeordnetes metrisches Modell. Bei älteren Ständen zuerst die Karten aktualisieren. Im Gebäudeinneren wird im Abstand von drei Metern der Median aus mindestens fünf gültigen Zellen eines 3 × 3-Felds mit der obersten modellierten Dachfläche verglichen. Berücksichtigt werden native Dachflächen sowie sichtbare, als Dach markierte Platten und Flächen. Ohne belegte Höhenkote wird für den reinen Formvergleich der Median von Oberfläche minus Modell abgezogen. Die absolute Höhe bleibt offen. Ein positiver Restwert bedeutet, dass das Raster höher liegt. Bewuchs, Schornsteine, nicht deckungsgleiche Grundrisse und verschiedene Aufnahmedaten beeinflussen das Ergebnis.
- In **Dachvergleich → Neigung der einzelnen Dachflächen** passt SURVEY pro Fläche eine Ebene an die zugehörigen Originalzellen an. Ein räumlich verteiltes Fünftel bleibt als Kontrolle aus der Anpassung heraus. Es braucht mindestens 24 verteilte Anpassungszellen und sechs Kontrollzellen. Die robuste Gewichtung dämpft einzelne Ausreißer. Die Steigungen in Prozent, der örtliche Höhenversatz und die Abweichungen zur Ebene helfen, mögliche Fehler bei First und Traufe zu unterscheiden. Die Kontrollen stammen aus demselben Raster. Sie ersetzen keine zweite unabhängige Vermessung.
- **Gelände in 3D** verbindet das Modell für die Anzeige mit dem digitalen Geländemodell und den amtlichen Umrissen. Bei fehlender Höhenkote wird der Dachmedian nur als Sichtbezug verwendet. **Oberfläche in 3D** zeigt das digitale Oberflächenmodell ohne gezeichnete Bauteile. Grün bis Blau zeigt die Höhe über Grund, einschließlich Bewuchs. Zwischen den Ansichten kann man bei gleicher Blickrichtung wechseln. Die Höhen unter der Maus beziehen sich auf die Zellmitten des angezeigten Dreiecks. Das Relief verwendet im Abstand von etwa einem Meter ausgewählte Zellen. Zwischen den Zellen dargestellte Dreiecke können an abrupten Kanten steil verlaufen. Bei fehlenden Werten bleiben Lücken. Die Ansicht überträgt keine Höhendaten in GLB oder PLAN. Das [0,5-m-Raster aus Solar Tirol](https://natur-raum.provinz.bz.it/de/solar-tirol) beruht auf der Befliegung vom November 2013. Das Abrufdatum ist getrennt angegeben.
- Für einen absoluten Bezug unter **Höhenbezug des Modells** die Kote eines bekannten Punkts in beiden Systemen und den Beleg eingeben. Nur die Differenz dieser beiden Koten geht in den Vergleich ein. Die Modellgeometrie bleibt unverändert. Ein Agentenwerkzeug darf diesen Bezug nicht setzen.

## Prüfung und Ausgabe

Unter **Datei → Mit anderem Aufmaß vergleichen** öffnest du den zweiten Stand daneben. Bei gleicher amtlicher Hausnummer, gleichem Gebäude und metrischer Geometrie lassen sich Blickrichtung und Abbildungsmaßstab gemeinsam führen. Die Höhen bleiben auf die jeweiligen Modellnullpunkte bezogen. Wähle in beiden Ansichten je eine Wand oder Öffnung für den horizontalen Abstand der Mittelpunkte. Die Zuordnung erfolgt von Hand.

**Öffnungen** vergleicht zwei ausgewählte Geschosse in der gemeinsamen Karte. Bestimme den horizontalen Suchradius von 0,02 bis 5 m. Ein mögliches Paar liegt nur vor, wenn beide Mittelpunkte gegenseitig genau einen Kandidaten im Radius haben und die Wandrichtungen höchstens 15° voneinander abweichen. Gegenläufige Achsen sind zulässig. Die Liste zeigt zuerst große Abweichungen sowie den Breitenunterschied rechts minus links. Per Klick lassen sich die Bauteile in beiden Modellen markieren. Mehrdeutige Treffer und fehlende Gegenstücke werden getrennt geführt. Der Export enthält die ausgewählten Geschosse, Kennungen, Suchparameter und offenen Stellen. Gleichartige Ausrichtung und Nähe beweisen weder die Identität einer Öffnung noch die Genauigkeit des Modells. Die Projekte bleiben getrennt.

Unter **3D → Darstellung** wechselt **Perspektive** zur räumlichen Ansicht. Der Bildwinkel ist von 15° bis 72° einstellbar. **Parallel** erhält den Abbildungsmaßstab unabhängig von der Tiefe. In der Kartendarstellung und im synchronisierten Modellvergleich bleibt die Parallelprojektion aktiv. Die gewählte Perspektive lässt sich auch als PNG sichern. Sie ändert keine Maße oder Kamerabezüge.

In der Raumprüfung wird die PLAN-Kontur dem zugeordneten Flächenaufdruck gegenübergestellt. Bei Achskonturen wird dafür die Vereinigung der Wandstreifen innerhalb der Kontur abgezogen. Überlagerungen zählen nur einmal. Türschwellen bleiben Bestandteil des Wandstreifens. Offene Teilzonen, Treppen und fehlende Dicken verhindern einen eindeutigen Vergleich. Die Kontrollfläche ersetzt keine normgerechte Flächenermittlung und ändert keine PLAN-Raumschlüssel.

**Prüfbericht speichern** dokumentiert unter anderem Wand- und Öffnungsmaße, Objektbezüge, offene Eingaben, Pass- und Kontrollpunkte, Kartenquellen, Restabweichungen, Annahmen und die Agentenläufe. Der Bericht kann personenbezogene Daten und Gesprächsinhalte enthalten. Unter **3D → Darstellung** kannst du die Modellansicht als PNG oder eine metrische Darstellung als GLB speichern. Die Darstellung enthält auch farbliche Annahmen und Ausbaudetails. Eine Wand mit unbekannter Dicke bleibt im Fachmodell ohne Dickenwert.

**PLAN-Entwurf** zeigt vor dem Speichern die verwendbaren Bauteile oder den ersten offenen Prüfschritt. **Zeichnung speichern** erzeugt eine neue PLAN-Zeichnung in JSON. **Speichern und in PLAN öffnen** startet zusätzlich die gewählte Windows-Anwendung. Beim ersten Aufruf KIONOV.plan.exe auswählen oder vorher SURVEY_PLAN_EXE auf das installierte Programm setzen. Prüfe die Zeichnung in PLAN und speichere sie dort als neues Projekt. Kompatible Wände, Öffnungen mit Wandbezug, Ebenen, Platten, Treppen, Raumtexte, Teilgeschosse und freie Baukörper werden übersetzt. Für eine solche Zeichnung müssen die dafür benötigten Maße und Zuordnungen vorliegen. Eine technische Importprüfung allein belegt keine Maßhaltigkeit. Die Detaildarstellung, Bildbezüge, Annahmen, Adressdaten und der vollständige Prüfverlauf bleiben im SURVEY-Projekt. Die Rückgabe an ein bestehendes Projekt folgt dem [PLAN-Vertrag](Anbindung.md) mit Auftrag, Messkontrolle und Revisionsschutz.

## Kommandozeile

Die Befehle verwenden dieselben Rechen- und Prüfmodule wie das Fenster. Für neu erzeugte Dateien freie Namen wählen. Ein Auftrag für `--astra` enthält `frage`, `dateien` als Liste, optional `adresse`, `internet`, `selbstpruefung`, `neu_abrufen`, `einzelbilder`, `von` und `bis`. Im Dateiauftrag muss der Internetzugriff ausdrücklich aktiviert sein. Die Zeiten sind Sekunden. Ein reiner Kartenauftrag benötigt nur Adresse und Internetfreigabe.

```text
kionov-survey --ort Kartenauftrag.json Standort.json
kionov-survey Haus.survey.json --perspektive
kionov-survey --perspektivbild Haus.survey.json Perspektive.png
kionov-survey Links.survey.json --gegen Rechts.survey.json --oeffnungsbericht Vergleich.json --paare 0/0,1/1 --radius 1.0
kionov-survey Haus.survey.json --gelaende --blatt
kionov-survey Haus.survey.json --oberflaeche --blatt
kionov-survey --astra Auftrag.json Vorschlag.json
kionov-survey --entwurf Vorschlag.json Haus.survey.json
kionov-survey --astra Prüfung.json Änderung.json Haus.survey.json
kionov-survey Haus.survey.json --3d
kionov-survey Haus.survey.json --original 1 --unterlage --ebene 0
kionov-survey Haus.survey.json --lage --osm
kionov-survey Haus.survey.json --dachvergleich --blatt
kionov-survey Haus.survey.json --gegen Variante.survey.json
kionov-survey --check Haus.survey.json
kionov-survey --bericht Haus.survey.json Nachweise.json
kionov-survey --bild Haus.survey.json Bild.png
kionov-survey --glb Haus.survey.json Modell.glb
kionov-survey --plan-entwurf Haus.survey.json Zeichnung.json
```

Der Befehl `--astra` schreibt einen Vorschlag oder einen Fehlerbefund. Eine reine Auskunft enthält kein neues Modell. Der getrennte Schritt `--entwurf` prüft die gewählte Fassung beim Speichern und Wiederlesen. Die Nummerierung der Geschosse beginnt bei 0, die der Bildbelege bei 1.
