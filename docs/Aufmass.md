# Räumliches Aufmaß

## Einrichten

Die Rust-App liest PLAN, verwaltet Entwürfe und enthält den Quelltext der lokalen Fachwerkzeuge. Für die Verarbeitung werden zwei Python-Umgebungen benötigt. Unter Windows reicht **Datei → [Rechenwerkzeuge](Werkzeuge.md)** für Prüfung, Einrichtung und Reparatur. Wenn beide Umgebungen einsatzbereit sind, kannst du sie direkt verwenden.

### Manuell mit uv einrichten

Die folgenden Befehle sind eine Alternative für die Entwicklung.

```powershell
$base = Join-Path $env:LOCALAPPDATA KionovSurvey
$env:SURVEY_PYTHON = Join-Path $base 'tools312\Scripts\python.exe'
$env:SURVEY_SFM_PYTHON = Join-Path $base 'venv\Scripts\python.exe'
if (!(Test-Path $env:SURVEY_PYTHON)) { uv venv --python 3.12 "$base\tools312" }
if (!(Test-Path $env:SURVEY_SFM_PYTHON)) { uv venv --python 3.11 "$base\venv" }
uv pip install --python $env:SURVEY_PYTHON -r requirements.txt
uv pip install --python $env:SURVEY_SFM_PYTHON pycolmap==4.2.1 numpy==2.4.6
```

Der Windows-Build findet diese Standardorte selbst. Bei abweichenden Orten die beiden Variablen auch beim Start setzen. Zum Starten der Beispielansicht braucht man die Pakete nicht.

## Mit einem eigenen Aufmaß beginnen

Für eine Neuaufnahme brauchst du kein PLAN-Projekt. Lege in der Zeichnung die Geschosse an und öffne **Aufnahmen**. Ordne im Messlauf die Quellen über Einpassung und getrennte Kontrollen zu. Die [gemeinsame Auswertung](Fusion.md) zeigt widersprüchliche Kanten und fehlende Sicht. Über **Übergabe** kannst du Messobjekte schrittweise in die Zeichnung übernehmen. Mit dem [Messbuch](Messbuch.md) stellst du die geprüften Maße für einen späteren PLAN-Auftrag zusammen.

## Vom PLAN-Stand zum Messlauf

1. Ein neues Projekt mit Geschossen in PLAN anlegen oder ein bestehendes öffnen und speichern. In SURVEY mit Strg+O die .kplan öffnen. Für die Rückgabe in PLAN unter Baustelle → Fachmodule einen Auftrag erstellen und in SURVEY unter Aufnahmen ausdrücklich verknüpfen. Ein abgelaufener oder fehlender Auftrag sperrt die PLAN-Ausgabe. Das lokale Aufmaß kann weiter bearbeitet werden.
2. Unter Aufnahmen Dateien oder einen Ordner ablegen. Die Auswahl ersetzt die aktuelle Quellenliste. Übernommene Bauteile bleiben erhalten. Die oberste Ordnerebene wird berücksichtigt. In „Räumliches Aufmaß“ Bereich, Geschoss, Herkunft und Einheit für XYZ, PCD, PLY, LAS oder LAZ angeben. Die lokale Einwilligung prüfen. Für getrennte Einwilligungen und unterschiedliche XYZ-Einheiten getrennte Messläufe anlegen.
3. „Räumlich rekonstruieren“ starten. Bildfolgen (JPEG, PNG, HEIC, HEIF) und Videos (MP4, MOV, WebM) benötigen mindestens drei verwertbare, überlappende und seitlich versetzte Ansichten. Am besten mehrere scharfe Ansichten mit deutlicher Parallaxe und texturierten Flächen aufnehmen. E57 liefert eine Gruppe pro Station. XYZ erwartet die ersten drei Spalten X Y Z mit Punkt als Dezimalzeichen und Leerraum als Trenner. PCD unterstützt auch binär komprimierte Punktdaten mit x, y, z. Bei HEIC und HEIF zählt das Hauptbild. Hilfsbilder gelten nicht als unabhängige Aufnahmen. PLY liest die Punkte aus vertex mit x, y und z in Dateireihenfolge, als Text oder binär in beiden Bytefolgen. Dreiecksflächen liefern keine zusätzlichen Messpunkte. LAS und LAZ verwenden Versatz und Skalierung aus dem Dateikopf. Die gewählte Einheit bezieht sich auf diese skalierten Werte. Die Messpunkte einer Station werden in Metern gehalten. Die Kameralösung bleibt bis zur Einpassung relativ.
4. Eine Gruppe wählen. Die Vorschau lässt sich drehen, neigen und zoomen. Mit einem Klick einen Punkt auswählen oder einen Punktindex eintragen. „Original“ zeigt die Originalkoordinate und bei Bildpunkten die zugehörigen Bildmessungen mit markierter erster Ansicht. Index 0 bezeichnet den ersten gültigen eingelesenen Punkt. In E57 können ungültige Zeilen entfallen. Die Anzeige zeigt nur eine Stichprobe.
5. Mindestens drei räumlich verteilte Passpunkte und mindestens einen zusätzlichen Kontrollpunkt pro Gruppe zuordnen. Zielwerte im lokalen PLAN-System in Metern eintragen. Die tatsächliche unabhängige Messung muss vor Ort erfolgen. Die App prüft verschiedene Punktindizes und Zielkoordinaten. Prüfperson, Datum, Messart, zulässige Abweichung und Ebenentoleranz in Metern dokumentieren. Mit Bereichsgrenzen eine Teilmenge in PLAN-Koordinaten auswählen.
6. „Einpassen und Flächen erkennen“ berechnet die Transformation je Gruppe. Die Scans behalten ihren Maßstab. Bildverbände erhalten einen Maßstab durch die zugeordneten Punkte. Ein fehlerhafter Bezug sperrt die Modellbildung. Die Restfehler umfassen XYZ, Betrag, Median, Maximum und bei mindestens 20 Beobachtungen das 95. Perzentil. Der Überlappungswert beschreibt den Anteil naher Punkte gegenüber bereits eingepassten Gruppen.
7. Flächen mit der Punktwolke vergleichen und in den Entwurf übernehmen. Jeder Lauf erhält einen Prüfwert. Wand, Decke und rechteckige Aussparungen einzeln bearbeiten. Der Ursprung liegt unten links, der Winkel dreht um Z. Die Wand verläuft entlang der lokalen X-Achse, ihre Dicke entlang +Y. Bei Decken entspricht die zweite Ausdehnung der lokalen Y-Richtung. Die Dicke wächst entlang +Z. Unbekannte Dicken bleiben offen. Eine Lücke braucht einen bestätigten Randbeleg. Bei Verdeckung die vermutete Öffnung verwerfen. Tür oder Fenster erst nach Befund wählen.
8. Für eine Nachaufnahme am Bauteil einen Messauftrag anlegen, ergänzen und bei Bedarf Geometrie fixieren. Neue Quellen einlesen und mit Bereichsgrenzen auf die betroffene Stelle eingrenzen. Der Vergleich nutzt Geschoss, Typ, Anfangspunkt, Richtung und Ausdehnung. Starke Abweichungen können neue Kandidaten erzeugen. Manuelle, gesperrte und ausgewählte Bauteile bleiben bei erkannter Übereinstimmung erhalten. Den neuen Befund mit der bestehenden Geometrie vergleichen und als Zusatzbeleg behalten, verwerfen oder den nicht fixierten Umriss ersetzen. Bei zwei parallelen Messflächen kann die Dicke aus der ausgewählten Gegenfläche abgeleitet werden. Dazu die Zugehörigkeit vor Ort prüfen. Im Abschnitt „Messläufe und selektive Rücknahme“ kann ein Lauf zurückgenommen werden. Strg+Z und Strg+Y bearbeiten den lokalen Verlauf.
9. Für die Übernahme das betroffene PLAN-Objekt über seine Kennung referenzieren oder für neue Elemente das Feld frei lassen. Messbelege ergänzen, Geometrie prüfen und eine Teilmenge auswählen. Strg+S speichert unter neuem Namen. Zum Fortsetzen dieselbe .kplan öffnen und den JSON-Entwurf laden. Die App prüft beim Export Quellstand und Aufnahmeprüfwerte.
10. Ein freies Verzeichnis für IFC4 mit Quellenmanifest oder für survey.candidates.json wählen. Der IFC-Export benötigt vollständige Dicken und verwendet stabile Objektkennungen. Öffnungen verweisen auf ihre Wände. Die App liest die erzeugte IFC-Struktur vor dem Schreiben zurück. Der PLAN-Entwurf trennt offene Eigenschaften vom Prüfergebnis. Ein anderer Inhalt für denselben Vorgang erfordert einen neuen Auftrag. Import, konkrete Modelländerung und Rücknahme in PLAN sind separate Aktionen im empfangenden Programm.

## Lokale Ebenen in XYZ

Für bereits in ein lokales Ebenensystem projizierte Daten die XYZ-Dateien eines gemeinsamen Ordners einzeln wählen. „XYZ als lokale Ebenen mit zugehöriger _polygon_0.json einpassen“ aktivieren. Zu jeder Datei mit dem Stamm NAME muss NAME_polygon_0.json im selben Ordner stehen. Einträge u, v, normal, offset und first_point werden geprüft. Die Abbildung lautet x·u + y·v + (z + offset)·normal. Der erste Punkt liegt auf der Ebene und dient der Konsistenzprüfung. Die Bezugssysteme und ihre Prüfwerte werden im Messlauf gespeichert und beim Export erneut geprüft.

Die Ebenen bilden eine gemeinsame Punktgruppe. Auch bei Kombination mit anderen Gruppen werden die vorsegmentierten Umrisse getrennt ausgewertet. Für die rechteckige Modellierung werden nur annähernd senkrechte oder horizontale Flächen bis drei Grad Abweichung vorgeschlagen. Neigung und Normalen bleiben unter den Quellbelegen sichtbar. Rechteckige Lücken können Abschattungen sein. Unabhängige Messkontrollen sind auch bei einem vorhandenen Vergleichsmodell erforderlich.

## KI-Agent

Im Gespräch den Auftrag in eigenen Worten eingeben. Die Schnellprüfung darüber arbeitet mit lokalen Regeln. Für freie Eingaben verwendet SURVEY die [gewählte Verbindung](KI.md). Ein eigenes Modell muss strukturierte JSON-Antworten liefern. Ohne KI bleiben manuelle Eingaben und geometrische Berechnungen verfügbar.

Der KI-Agent erhält den Fragetext, die letzten vier Gesprächsschritte und reduzierte Angaben zur Auswahl wie Objekttyp, Sperrstatus und vorhandene Befundarten. Keine vertraulichen Angaben eingeben. Originaldateien, Messpunkte und Modellgeometrie werden dem Dienst nicht übermittelt. Der Gesprächsverlauf bleibt im Arbeitsspeicher. Bei Projektwechsel und Laden eines Fachentwurfs wird er geleert. „Neues Gespräch“ setzt den Bezug zurück. Bei einem eigenen Server kann jede Teilfrage bis zu 165 Sekunden dauern. „KI-Anfrage abbrechen“ trennt die Verbindung. Die manuellen Werkzeuge bleiben verfügbar.

Der KI-Agent bereitet die Aufnahmeauswahl, Rekonstruktion, Einpassung und Modellbildung vor. Bei der Bearbeitung sind Auswahl, Sichtprüfung, Messaufträge, Achswendung, Sperren, einzelne Maßänderungen und Rücknahme möglich. Öffnungen werden ab Wandanfang gezählt. Der Grundriss in der Vorschau zeigt Standort und Blickrichtung. Die Position ist ein Vorschlag. Sicht und Zugang müssen vor Ort geprüft werden. Einzelne Maße mit Einheit angeben, etwa „Verschiebe das zweite Fenster zwei Zentimeter nach rechts“. Eine Rückfrage im selben Feld beantworten. Jede Vorschau vor dem Anwenden kontrollieren. Die App prüft die Messangaben nochmals lokal. Der Entwurf bleibt bis zur Bestätigung unverändert. Das Modell hat keinen Schreib-, Freigabe- oder Versandzugriff.

## Datenhaltung und Grenzen

Lokale Entwürfe bis 32 MiB enthalten Pfade, Geometrie, Prüfdaten und gegebenenfalls Bildvorschauen. Die vollständigen Punktbestände und Bildzuordnungen liegen separat unter %LOCALAPPDATA%\KionovSurvey\clouds. Sie sind durch SHA-256 adressiert. Für weitere Messungen Originale und Cache verfügbar halten, nach einem Cacheverlust neu rekonstruieren. Bei der Rekonstruktion verwirft „Ergebnis verwerfen“ die Antwort. Der Rechenprozess kann im Hintergrund weiterlaufen. Nur vertrauenswürdige lokale Dateien öffnen. Das externe Manifest enthält Dateinamen, Quellenbezüge und Messprotokoll. Weitergabe separat prüfen.

COLMAP liefert eine dünne Punktwolke. Texturarme, spiegelnde oder verdeckte Bereiche erfordern Nachaufnahmen. Die Segmentierung sucht vertikale Wandebenen und horizontale Rechteckflächen. Kurven, geneigte Bauteile und unregelmäßige Begrenzungen erfordern gesonderte Bearbeitung. Eine horizontale Fläche ist zunächst eine Deckenhypothese. Fehlende Messpunkte allein belegen keine Tür. Dichte Oberflächenrekonstruktion, vollautomatische semantische Klassifikation und eine formale IFC-Konformitätsprüfung gehören nicht zum nachgewiesenen Stand.

Der Test spatial_workflow verwendet temporäre Messungen. Der in SURVEY-05 erwähnte Originaldatensatz und eine reale Baustellenabnahme sind separat erforderlich.

## Maßprüfung, Sichtlücken und Nachaufnahme

Passpunkte und Kontrollpunkte eindeutig benennen. Eine Kennung darf über Stationen hinweg nur dieselbe Rolle haben. Ein Kontrollpunkt darf auch unter anderer Kennung kein Einpassziel wiederholen. Die Lagekontrolle allein belegt weder die Länge einer Wand noch ihre Dicke.

Die Auswertung vergleicht die Umrisse in 24 Streifen mit den äußersten Messpunkten. In den Quellinformationen stehen die ursprünglichen Spannweiten und die Abweichungen. Bei dünner Punktabdeckung, konkurrierenden Kanten oder unsicheren Grenzen die Kantenprüfung begründen. Das 95. Perzentil der Ebenenabstände ist keine Genauigkeitsgarantie für den Umriss. An Lücken prüft SURVEY die vier Ränder, abweichende Tiefen und widersprechende Bildpunkte. Eine leere Fläche kann verdeckt sein. Unklare Befunde einzeln als Verdeckung kennzeichnen oder als Öffnung prüfen. Nur bei belegter Laibung Typ, Maße und Sichtbeleg bestätigen.

Unter „Maßkontrolle und Unsicherheit“ Protokoll, unabhängig gemessene Spannweiten und Toleranz in Metern eingeben. Die Toleranz darf die Grenze des Messlaufs nicht überschreiten. Für eine Dicke sind ein Quellbeleg und ein getrennter Kontrollbeleg erforderlich. Bei einer Gegenfläche müssen beide Endabstände innerhalb der Toleranz liegen. Ohne Beleg die Dicke offen lassen.

„Nächste Aufnahme diesem Bauteil zuordnen“ bereitet eine Kameraposition vor. Zugänglichkeit prüfen und Koordinaten korrigieren. Nach der Einpassung genau eine Messfläche auswählen. Eine passende parallele Nachaufnahme lässt sich direkt als Gegenfläche zuordnen. Eine Umrissänderung erfordert neue Kontrollen. Im Wandschnitt liegen ursprüngliche und neue Öffnungsränder über dem Entwurf. Die Ziehpunkte verändern einzelne Laibungen. Die Zahlenfelder erlauben dieselbe Korrektur per Tastatur. Frühere Entwürfe desselben Projekts lassen sich im leeren Arbeitsbereich neu zuordnen. Quellen erneut einpassen, jeden Bezug neu wählen und die Maße neu bestätigen. Der frühere Auftrag wird dabei verworfen.

„IFC und Manifest wieder einlesen“ prüft den Ausgabeordner gegen die aktuelle Entwurfsauswahl mit ihren Originalquellen. Die Prüfung unterstützt das eigene IFC4-Ausgabeformat mit rechteckigen Extrusionen. Für Änderungen den Fachentwurf öffnen. Die lokale KI kann eine Achswendung vorschlagen. Maßkorrekturen müssen als Zahl in Metern oder Grad in der Frage vorkommen.

## Abgesetzte Ränder und Messgrenzen

Bei einer Sichtlücke nennt die Fachfläche den betroffenen Rand, die Abdeckung aus zehn Streifen und gegebenenfalls den Tiefenversatz einer zweiten Fläche. Das Vorzeichen gilt entlang der Flächennormalen der Auswertung. Welche Seite außen liegt, ist daraus allein nicht ersichtlich. Die Kennungen für Gruppe und Originalpunkt führen zur Messung. Ältere Läufe für diese Diagnose erneut auswerten.

Rückläufe nahe einer Laibung können zum Rahmen gehören. Eine durchgehende Kante weiter innen oder eine in Lage und Tiefe übereinstimmende Kante an einem anderen ungesicherten Rand erfordert eine Sichtprüfung. Die Zuordnung arbeitet ausschließlich mit Messpunkten. Beim manuellen Anlegen aus einem solchen Befund bleibt die betroffene Spannweite bis zur Messung offen. Ein unklarer Befund ist kein Nachweis einer Verdeckung.

„Nachaufnahme bei …“ setzt das Aufnahmeziel auf die betreffende Wand und schlägt eine veränderbare Kameraposition vor. Die Zielhöhe bezeichnet den Suchbereich. Abstand zur Fassade und die tatsächliche Laibung unabhängig messen. An den Höhenextremen zeigt SURVEY, in wie vielen Streifen die Messung den Rand erreicht. Auch eine dicht belegte obere Messgrenze kann durch den Aufnahmeausschnitt entstehen. Wandfuß und Abschluss gemeinsam mit Überstand erfassen und die Höhe an derselben Station kontrollieren. Die PLAN-Ziele der Wand und ihrer Öffnungen bleiben beim Anlegen des Messauftrags bestehen.

## Einpassung und Abnahme nachprüfen

Für jede Station die Punktnummer und eine eindeutige Kennung angeben. X, Y und Z in Metern ausdrücklich eintragen, auch bei Null. Dieselbe Punktkennung in mehreren Stationen setzt dieselben Zielkoordinaten und dieselbe Rolle voraus. Nur die Passpunkte bestimmen die Transformation.

Optional unter „Unabhängige Kontrollstrecke ergänzen“ zwei Punktnummern derselben Aufnahme außerhalb der Passpunkte wählen. Die gemessene räumliche Länge und eine eigene Streckenkennung eintragen. Die Strecke ergänzt die Lagekontrolle. Für Passpunkte und Kontrollpunkte zeigt der Bericht getrennt den quadratischen Mittelwert der Fehlerbeträge (RMS), das Maximum und die Abweichungen je Achse. Bei Strecken gilt eingepasste Länge minus Feldmaß. Überschreitet auch nur ein Betrag die Grenze, bleibt der Bericht sichtbar und es entstehen keine übernehmbaren Flächen.

Unter „Einpassung für dieses Bauteil korrigieren“ die gespeicherten Werte zurückholen. Dazu müssen die ursprünglichen Aufnahmen in derselben Reihenfolge geladen sein. Die Korrektur neu einpassen und die zugehörige Fläche ausdrücklich auswählen. Entwurf beibehalten oder den neuen Umriss übernehmen, anschließend erneut kontrollieren. Andere Bauteile behalten ihren bisherigen Messlauf.

Für jede Öffnung eine eigene Kontrollkennung, Abstand zur nächstgelegenen Laibung vom gewählten Wandende aus, Brüstung, Breite und Höhe erfassen. Bei bodengleichen Türen die Null ausdrücklich eintragen. Der Wechsel des Messendes leert das Abstandsmaß. Beim Wenden der ganzen Wand bleibt das physische Bezugsende erhalten. Fehlende Kontrollen in älteren Entwürfen vor der Ausgabe ergänzen.

Der Messbericht zeigt Abweichungen in Millimetern, jeweils Entwurf minus Feldmaß. Beim Speichern der PLAN-Rückgabe oder des IFC-Pakets entsteht im gewählten Ordner auch Messbericht.txt. Die Kennungen machen Bezüge prüfbar. Die tatsächliche Unabhängigkeit der Messungen muss die Prüfperson vor Ort sicherstellen.

## Nachaufnahme am vorhandenen Entwurf

Als Aufnahmeziel die Wand wählen. Die ergänzenden Dateien räumlich rekonstruieren, mit eigenen Passpunkten einpassen und unabhängig kontrollieren. „Nachaufnahme mit bisherigen Wandpunkten auswerten“ lädt die eingepassten Originalpunkte aus den lokalen Messläufen. Der Vergleich benutzt den aktuellen Wandumriss. Er funktioniert auch dann, wenn die neue Station allein keine vollständige Fläche ergeben hat. Identische Punktbestände zählen einmal. Die beteiligten Stationen, Punktnummern und Abstände zur Fläche sind am Vergleich einsehbar. Bei fehlendem lokalem Punktbestand die Quellen erneut rekonstruieren.

Nur Öffnungen mit Unterstützung aus bisherigem Lauf und Nachaufnahme an den Rändern zur Übernahme auswählen. Eine eindeutige Überlagerung aktualisiert die Öffnung mit ihrem bisherigen PLAN-Bezug. Fixierte oder mehrdeutige Zuordnungen bleiben unangetastet. Unklare Stellen am Original prüfen. Eine nicht sichtbare Brüstung oder ein fehlender Wandabschluss braucht weiterhin eine Messung. Eine Gegenfläche für die Dickenprüfung separat zuordnen.

## Feldaufmaß ohne automatische Fläche

Mit „Feldaufmaß eingeben“ oder im räumlichen Arbeitsplatz starten. Herkunft, Einwilligung, Bereich und Geschoss angeben. Ohne erfolgreiche Registrierung „Direktes Feldaufmaß im PLAN-System“ öffnen. Bei eingepassten Aufnahmen „Fläche aus Feldmaßen ergänzen“ verwenden. Zwei Endpunkte A und B auf gleicher Höhe, Höhe der Wand oder Tiefe der Decke und eine eigene Messkennung eingeben. Die Materialseite verläuft links von A nach B. Beide Endpunkte durch eine zweite Messung mit eigener Kennung in XYZ kontrollieren. Die App prüft die räumlichen Abstände in Metern. Direkte Messungen stehen separat im Bericht. Sie enthalten keine berechnete Kamerapose.

Im Entwurf die Dicke belegen und jede Öffnung mit Typ, Lage, Maßen und Sichtbeleg erfassen. Unabhängige Maßkontrollen bleiben erforderlich. Über „Feldmessung korrigieren“ eine direkte Messung wieder aufrufen und nach dem Vergleich übernehmen oder verwerfen. Ein Entwurf bleibt an seinen PLAN-Stand gebunden.

PLAN nimmt über den Scanimport Wände mit Dicke und typisierten Fenstern oder Türen an. Variable BIM-10-Wandprofile vor einer Korrektur in PLAN klären. BIM-12-Schichtdecken werden als eigene Bezüge mit Unterkante und Quelldaten angezeigt. Eine Rechteckfläche ersetzt keine Schichtdecke. Für separate, geprüfte Rechteckflächen steht der IFC-Export zur Verfügung.

## Profilwand aus PLAN vergleichen

Im räumlichen Aufmaß eine Wand wählen und unter „PLAN-Wand“ die bestehende BIM-10-Profilwand zuordnen. Die Profilwand bleibt für den Ersatz durch eine einfache Wand gesperrt. Der Vergleich hat eine eigene lokale Ausgabe.

1. Anfang A, Ende B und Richtung mit der Messung abgleichen. Bei Gegenrichtung beginnt die Messung an B. Die Wand wird dadurch nicht gewendet.
2. Vergleichsgrenze in Metern eintragen. Je Station eine eindeutige Belegkennung, Achsabstand und Messseite außen, mittig oder innen angeben. Bei Bögen gilt die Länge entlang der Achse. Fuß und Kopf sind absolute PLAN-Z-Werte. Die Dicke wird quer zur Achse gemessen.
3. Alternativ einen eingepassten Kontrollpunkt als Fuß oder Kopf übernehmen. SURVEY prüft den seitlichen Abstand zur jeweiligen Wandseite gegen die Grenze des Messlaufs. Die übernommenen Werte sind bearbeitbare Kopien. Die vorhandene Dickenkontrolle kann genau einer Station zugeordnet werden.
4. Eine PLAN-Öffnung wählen. Laibungsabstand und Breite sind Achsmaße, die Brüstung ist relativ zum örtlichen Fuß. Bei aufgeweiteten Laibungen bestimmt die Messseite die Sollbreite. Bereits kontrollierte und zugeordnete Öffnungen sind als Maßbeleg auswählbar. Gerade Strecken lassen sich bei einer Bogenwand nicht direkt als Bogenmaße verwenden.
5. Der Bericht zeigt Ist minus Soll in Millimetern. Ohne Vergleichsgrenze gibt es keine Toleranzbewertung. Bei Dachbindung berücksichtigt SURVEY die Dachunterseite, den senkrechten Abstand, die Neigung der Wand und die lokale Dicke. Bei Firstwechsel, Aussparungen, fehlender Dachfläche oder unklarem Höhenbezug bleiben betroffene Werte offen.
6. Mit Strg+S die Stationen im Fachentwurf sichern. Nach einer Änderung der Achse, des Messlaufs oder der PLAN-Revision den Bezug erneut prüfen. „Vergleich als Text speichern“ prüft den aktuellen PLAN-Stand und die beteiligten Messläufe und schreibt eine neue lokale Textdatei. Der Bericht enthält auch offene Punkte und ist keine Freigabe.
