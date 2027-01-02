# Vom Aufnahmeort zum bearbeitbaren Bestand

[Mobiler Einstieg](../Mobil/Aufmass.html) · [Bedienung und Grenzen](../Mobil/Lesen.md) · [KIONCAM1](../Mobil/Format.md) · [Räumlicher Messlauf](Aufmass.md) · [Rückgabe an PLAN](Planrueckgabe.md)

## Aufnahmen und Räume

In **Aufnahmen → Mobiles Aufmaß** eine verschlüsselte `.kaufnahme` öffnen, die Vorschau prüfen und ein lokales Depot wählen. Ortsnamen, Rollen, Messwerte, Unsicherheiten und Sensordaten bleiben im lokalen Fachentwurf. Die Passphrase wird nicht mitgespeichert. Im Unterordner `SURVEY-….Daten` liegen die lesbaren Originale nach Inhalt und Dateityp benannt. Der Speicherort muss lokale Dateiverknüpfungen unterstützen. Das Depot zusammen mit dem Fachentwurf schützen und sichern. Eine lokale Rücknahme entfernt keine Originale.

Bei einem Maß mit verknüpfter Datei prüft SURVEY das Original beim Übernehmen der Brüstung und vor der Ausgabe erneut. Fehlt es, dieselbe verschlüsselte Aufnahme nochmals in das bisherige Depot einlesen. Nur fehlende Originale werden ergänzt. Ein veränderter Beleg wird nicht überschrieben. Bei einem neuen Depot bleiben die ursprünglichen Dateipfade früherer Messläufe bestehen. Messung und Kontrolle brauchen getrennte Belege. Ein Bild allein ersetzt kein Maß.

Den gewünschten Ort als Messlauf vorbereiten. Das ersetzt die aktive Dateiauswahl und noch nicht gesicherte Passpunkte. Fotos (JPEG, PNG, HEIC, HEIF), Video (MP4, MOV, WebM bei lesbarem Codec) und Scans (XYZ, LAS, LAZ, PLY, E57) einzeln oder gemeinsam wählen. Lokale PCD-Dateien lassen sich zusätzlich einlesen. Für HEIC, HEIF, PLY und LAZ die [Rechenwerkzeuge](Werkzeuge.md) aktualisieren. Die Gerätevorschau hängt vom Browser ab. Einheit, Geschoss, Herkunft und Einwilligung prüfen. Für jeden Verband drei räumlich verteilte Passpunkte und mindestens einen eigenen Kontrollpunkt in PLAN-Koordinaten eintragen. Separate mobile Kontrollstrecken mit zwei weiteren Originalpunkten verbinden. Ein Kontrollmaß bestimmt weder den Maßstab noch die Lage.

Die mobile Bildprüfung liefert Hinweise vor Ort. Am Desktop nennt das Schema registrierte Ansichten pro Richtung und gemeinsame 3D-Punkte benachbarter Ansichten. Das sind Hinweise auf Bildanschlüsse. Auch bei vielen Treffern kann die Ecke verdeckt sein. Das Schema ist kein maßhaltiger Raumumriss. Ohne Bildverband die Scanüberdeckung und Originalpunkte im Messlauf prüfen.

Unter **Ohne Bildgeometrie** sind ausgelassene Aufnahmen und Videobilder aufgelistet. **Original ansehen** liest die Quelle erneut und gleicht ihren Prüfwert ab. Bei Video müssen auch Zeitstempel und Zeitbasis stimmen. Angezeigt wird ein verkleinertes Graustufenbild. Für einen Pass- oder Kontrollpunkt mit Bildbezug die Schaltfläche **Original** wählen und die Markierung in den zugehörigen Ansichten vergleichen. Ein unscharfes oder nicht registriertes Bild steuert keine räumlichen Messpunkte bei. Ein separat eingepasster Scan kann weiterhin ausgewertet werden.

Eine geänderte mobile Aufnahme unter derselben Projektkennung als höhere Revision einlesen. Geänderte Kontrollen oder entfernte und umgehängte Medien sperren abhängige Nachweise. Eine zusätzliche Aufnahme überschreibt keine frühere Entscheidung. Für die Nachmessung das Bauteil auswählen und **Nächste Aufnahme diesem Bauteil zuordnen** verwenden. Im Messvergleich nur die betroffene Öffnung auswählen. Strg+Z und Strg+Y für den lokalen Verlauf verwenden. Mit Strg+S den Fachentwurf sichern. Er ist an den geöffneten Quellstand gebunden.

## Eine Scanstation sichten und Flächen auswählen

Im Messlauf die Station wählen, die Ebenentoleranz in Metern eingeben und **Station vor dem Einpassen ansehen** öffnen. Die Z-Achse des Scans muss nach oben zeigen. Die Vorschau arbeitet in den ursprünglichen Stationskoordinaten. In der 3D-Ansicht eine Fläche auswählen, ihre Abmessungen und die Streuung der Punkte prüfen. P95 bezeichnet den Abstand zur Ebene, den 95 % der zugeordneten Messpunkte einhalten. Er sagt nichts über die Lage im Gebäude aus. Rote Kreuze markieren offene Sichtbereiche.

Bei mehr als 350.000 Punkten wählt SURVEY Originalzeilen über die Station verteilt aus und ergänzt sie mit Punkten aus dünn besetzten Bereichen. Im Bild werden höchstens 3.500 Punkte gleichzeitig gezeigt. Die Stationsvorschau bleibt vorläufig und wird beim Einpassen geschlossen. Messpunkte, Koordinaten und unabhängige Kontrollen für die Einpassung werden weiterhin am Original bestimmt.

Bei komplexen Scans ist die Flächenauswahl nach der Einpassung zunächst leer. Eine Fläche im Bild oder in der Liste markieren, den zugehörigen Haken setzen und nur die geprüfte Auswahl als Entwurf übernehmen. Die übrigen Flächen bleiben für den nächsten Durchgang verfügbar. **Wandflächen ohne kleine Abschnitte** erleichtert die Vorauswahl. Auch Schränke oder Raumteiler können große senkrechte Flächen ergeben. Ungeprüfte kleine Teilflächen schließen keine Raumkontur. Überschneidet sich ein Vorschlag mit einer bereits übernommenen Seite, das betreffende Bauteil gezielt nachmessen. Wanddicke, Raumzuordnung und jede Öffnung separat belegen.

## Eine Abweichung nachprüfen

Wenn die Einpassung außerhalb der Grenzen liegt, zeigt die Liste die größte relative Überschreitung zuerst. Die Rolle jedes Punkts bleibt sichtbar. **Zum Eintrag** führt zur selben Gruppe und zur ursprünglichen Zeile. **Größte Bildabweichung ansehen** öffnet die Marke im betreffenden Originalbild. Diese Ansicht ist ein Ausgangspunkt für die Prüfung. Sie allein sagt nicht, welche Beobachtung falsch ist.

Bei einer Kontrollstrecke bezeichnet Δ die berechnete Länge abzüglich der gemessenen Länge. **Original A** und **Original B** führen zu den beiden Endpunkten. Zuordnung, Einheit und die unabhängige Messung kontrollieren. Nach einer Korrektur neu einpassen. Solange die Grenze überschritten ist, bleibt die Übernahme gesperrt.

## Eine dokumentierte Kamera verwenden

Bei identischer Optik, Auflösung und Ausrichtung zuerst die gemeinsame Kalibrierung wählen. Liegt für **genau diese Einstellung** ein Kalibrierprotokoll vor, **Kalibrierprotokoll verwenden und Kamerawerte festhalten** aktivieren. Den Beleg benennen, die Originalgröße nach Ausrichtung in Pixeln und die aktive Bildfläche in Millimetern eintragen. Dazu kommen die Kammerkonstante c und der Bildhauptpunkt in Millimetern. Das Koordinatensystem beginnt oben links, X wächst nach rechts und Y nach unten.

Für die radiale Korrektur gilt `r_ideal = r_gemessen + K₁ r_gemessen³ + K₂ r_gemessen⁵` mit Radien in Millimetern um den Hauptpunkt. Beide Koeffizienten müssen ausdrücklich aus dem Protokoll hervorgehen. Ein fehlender Wert bleibt offen. Andere Bezugssysteme, Verzeichnung in Gegenrichtung, tangentiale Anteile, beschnittene oder bereits entzerrte Bilder verlangen eine dazu passende Kalibrierung. Bei wechselndem Zoom oder stabilisierten Videos mit variablem Ausschnitt keine festen Kamerawerte verwenden.

SURVEY hält die inneren Kamerawerte beim Abgleich fest. Für die spätere Kontrolle zeigt es jede Marke an ihrer ursprünglichen Stelle im Bild. Unpassende Bildabmessungen und mehrdeutige Korrekturen stoppen die Berechnung. Die Eingabe wird bei einer neuen Dateiauswahl zurückgesetzt. Der Messbericht nennt das verwendete Protokoll und seine Werte. Die unabhängigen Kontrollmaße bleiben erforderlich.

## Eine Ecke in mehreren Originalbildern bestimmen

Wenn in der Punktwolke keine Stützstelle genau auf der gewünschten Ecke liegt, im Bildverband **Punkt in mehreren Bildern markieren** wählen. An der ersten Stelle die Marke setzen. Mit der rechten Maustaste heranzoomen, den Ausschnitt bei Bedarf ziehen und den Punkt durch einen weiteren Klick korrigieren. Über **Nächstes Bild** oder die Bildliste mindestens zwei weitere seitlich versetzte Ansichten öffnen. Bei einem Video zeigen Zeit und PTS die genaue Stelle. Eine verdeckte Ansicht auslassen. Für jede Marke bleiben die Bildkoordinaten, die Prüfsumme des Originals und gegebenenfalls der Zeitbezug erhalten.

Die Eingabe braucht eine eigene Kennung, XYZ in Metern und die Rolle als Passpunkt oder unabhängiger Kontrollpunkt. Die Position entsteht zuerst aus den Bildstrahlen, ohne die Zielkoordinaten. Erst danach wird die Gruppe eingepasst. Jeder Punkt benötigt drei bis 32 verschiedene Ansichten, einen größten spitzen Schnittwinkel von mindestens 3° und eine dritte Richtung mit mindestens 1,5° Abstand zu beiden stärksten Blickrichtungen. Die Abweichung der Rückprojektion darf in keiner Ansicht über drei Bildpixel steigen. Die Werte beziehen sich auf das ausgewertete Bild mit höchstens 2 000 Pixeln an der langen Seite. Der Messbericht trennt Bildfehler, Winkel und räumliche Restfehler. Auch eine geringe Bildabweichung kann mit einer großen Maßabweichung einhergehen. Eine Marke fügt der gemessenen Oberfläche keine Punkte hinzu.

**Gemeinsame Kalibrierung** nur bei derselben Kamera mit identischer Brennweite, Bildgröße, Ausrichtung und gleichem Ausschnitt aktivieren. Die Einstellung entfällt bei einer neuen Dateiauswahl. Ein unplausibler Kameraverbund scheidet aus. Die betroffenen Ansichten bleiben mit einem Hinweis an der Quelle sichtbar, sofern es für sie keine andere verwendbare Lösung gibt. Für ältere Messläufe ohne gespeicherte Bildabmessungen die Originale für diese Funktion neu auswerten. Vorhandene Punktnummern bleiben lesbar.

## Konturen und Nachaufnahmen

Nach der Einpassung öffnet **Raumkonturen** die gemessenen Vorderseiten. Die Nummern verweisen auf bearbeitbare Messflächen. Rote Kreise kennzeichnen freie Wandenden. Die Verbindung zweier nicht paralleler Vorderseiten endet am berechneten Schnittpunkt. Sie verlängert eine gemessene Kante höchstens um den kleineren Wert aus Ebenentoleranz und Kontrollgrenze, maximal 150 mm. Die ursprüngliche Wand bleibt unverändert. Berechnet werden nur geschlossene Konturen mit gemeinsamem Höhenbereich im selben Abschnitt und Geschoss. Fläche und Umfang dienen dem Entwurf. Der separate Konturbericht `survey.outlines.json` enthält Eckpunkte in m und die zugehörigen Messläufe.

An einem gemeinsamen Rand können die Messpunkte der zuerst erkannten Fläche auch den Abschluss einer zweiten Fläche zeigen. SURVEY bezeichnet solche Anschlüsse als prüfbedürftig. Die zugehörigen Originalpunkte, die Zahl der belegten Randstreifen und die zusätzlich beobachtete Länge im Messvergleich prüfen. Am Anschluss ist weiterhin eine unabhängige Kontrolle nötig.

Unter **Bildkontur** lassen sich die vier Seiten einer möglichen Öffnung einzeln nachverfolgen. SURVEY projiziert gerade Linien aus registrierten Fotos oder Videobildern auf die gemessene Wand. Für ein Rechteck braucht es mindestens drei verschiedene Ansichten, je Seite mindestens zwei Blickpunkte mit ausreichendem Winkel und Messpunkte am Rand. **Kante im Original** prüft die Quelldatei und bei einem Video den Zeitbezug erneut. Die gelbe Linie markiert das im Original wiedergefundene Teilstück.

Widersprechen sich Bildkante und Tiefenmessung oder fehlt der räumliche Beleg, bleibt die Öffnung offen. Eine Kontur kann auch zu einem Bild an der Wand oder einer Verkleidung gehören. Die betroffene Seite schräg von beiden Seiten aufnehmen und das Maß vor Ort unabhängig prüfen. Ältere Bildverbände ohne gespeicherte Linien lassen sich für diese Ansicht aus den Originalen neu berechnen.

In 3D kennzeichnen rote Kreuze ungeklärte Sichtlücken. Eine Lücke mit belegten Laibungen, Sturz und erhöhter Unterkante kann ein Fenster sein. Bei einer offenen Unterkante am Wandfuß bleibt der Durchgang ungeklärt. Die sichtbaren Kanten, den Typ und den Bezug zum Fertigfußboden vor Ort prüfen. Ein Suchradius beschreibt die örtliche Abtastung und die Abweichungen. Er ersetzt keine unabhängige Messung.

Am Bauteil ein Aufnahmeziel festlegen. Bei einer neuen mobilen Revision am selben Ort **Nur zusätzliche Quellen vorbereiten** wählen. Die Einpassung prüft alle Passpunkte und Kontrollen. Die anschließende Flächensuche beschränkt sich auf das gewählte Bauteil und den angezeigten Suchrand. Für den Wandvergleich die bisherigen Messpunkte hinzunehmen. Geänderte Bezugsquellen zuerst korrigieren. Ein Wechsel des Ziels verwirft die zugeschnittene Vorschau.

## Verdeckte Fensterbrüstung

Öffne die letzte mobile Aufnahme und wähle den Messort. In einer gespeicherten PLAN-Grundlage kannst du das Fenster direkt im Modell auswählen. Öffne in den Eigenschaften **Brüstung vor Ort nachmessen**. Bei einer noch nicht zugeordneten Öffnung beginnst du im räumlichen Aufmaß unter **Brüstung nachmessen**. Ist die Reihenfolge der Fenster an der Wand eindeutig, kannst du sie für die Orientierung am Telefon beilegen. Die Abstände im Schema sind nicht maßstäblich. Speichere den Auftrag und übertrage ihn auf das Telefon. Die [Aufnahmeanleitung](../Mobil/Lesen.md#kamera-und-nachmessungen) beschreibt beide Beobachtungen.

Lies die neue `.kaufnahme` ein und öffne am selben PLAN-Fenster **Zur Prüfung im Aufmaß**. Bei eindeutiger Zuordnung öffnet sich die Brüstungszeile der zugehörigen Wand. Andernfalls prüfe zuerst die Zuordnung. Mit **Beide Mobilbelege zur Prüfung laden** kannst du Messwert, Kontrolle und Toleranz vergleichen. Der [Auftrag](../Mobil/Format.md#nachmessauftrag-und-rückweg) gilt nur für das gewählte Ziel. Er liefert keine Referenzstrecke für die Einpassung.

1. Die Sichtlücke am Original prüfen, als Öffnung bearbeiten und den Typ Fenster wählen. Den richtigen Wandanfang, die PLAN-Wand und das vorhandene PLAN-Fenster ausdrücklich zuordnen. Fehlende Breite und lichte Höhe getrennt messen. Der Suchbereich ist kein Feldmaß.
2. Unter **Brüstung nachmessen** die Verdeckung markieren, falls sie noch nicht vermerkt ist. Am selben Fenster von Oberkante Fertigfußboden zur Unterkante der Öffnung messen. Eine zweite, unabhängige Messreihe erfassen. Mobile Detail- und Fertigungsmaße oder direkte Feldeingaben mit Beleg und Unsicherheit in mm verwenden. Die Kontrollrolle bleibt der zweiten Messreihe vorbehalten. Für die Kontrolle dieselbe Höhe unabhängig neu beobachten. Bei einem schrägen Verlauf die Lage der Messpunkte und die Abweichung klären.
3. Die Vorschau zeigt Messwert und Abweichung. Der Entwurf verwendet die erste Messung. Die Kontrolle bleibt unabhängig. Sowohl der Betrag der Differenz als auch die quadratisch kombinierte Unsicherheit müssen innerhalb der gewählten Toleranz liegen. Die Unabhängigkeit der Messreihen ist vor Ort zu prüfen.
4. Nur die Brüstung übernehmen. Lichte Höhe, Station, Wand und benachbarte Öffnungen bleiben erhalten. Die übrigen Kontrollmaße, die Randbelege und die Auswahl anschließend bestätigen. Beim Wenden der Wand wandert die linke Laibung an die Station Wandlänge minus alte Station minus Öffnungsbreite.
5. Die PLAN-Teilmenge und den Vergleich prüfen. [Entwurf, Messbericht und späteren Importbeleg](Planrueckgabe.md) getrennt behandeln.

Bei einer möglichen Verdeckung zeigt SURVEY die beiden Bildquellen, ihren Blickwinkel und die Zahl der gemeinsamen Punkte vor dem unteren Drittel der Öffnung. Sind die bisherigen Aufnahmen einseitig, schlägt SURVEY die andere Seite vor. Dafür müssen in genau einem Bildverband mindestens drei gemeinsame Vordergrundpunkte aus zwei Richtungen mit mindestens 3° Abstand vorliegen. Die verwertbaren Blicke auf diesen Vordergrund müssen von derselben Wandseite kommen und zwischen 5° und 75° links oder rechts der Flächennormalen liegen. Gemischte Richtungen bleiben offen. Die Unterkante ist damit noch nicht vermessen.

Der Vorschlag folgt nur dem als Öffnung ausgewählten Befund an der unveränderten Stelle. Er erscheint auch im Nachmessauftrag für ein eindeutig zugeordnetes PLAN-Fenster. Beim Speichern prüft SURVEY die Originale des Messlaufs erneut. Der Standpunkt im Auftrag kann geändert werden. Am Telefon bleiben die tatsächliche Sicht und die Zugänglichkeit vor Ort zu prüfen.

Beim Speichern des Auftrags kannst du **Von links**, **Von rechts** oder **Von beiden Seiten** wählen. Gemeint ist die Position der Person vor dem Fenster. Der KI-Agent kann den ausdrücklich gewünschten Standpunkt in derselben Vorschau vorlegen, etwa bei „Die Brüstung an F120 ist verdeckt. Bitte noch einmal von links fotografieren.“ Vor dem Speichern kannst du ihn ändern oder weglassen. Die Lage des Fensters an der Wand und die Kontrollmaße bleiben davon unabhängig.

In einer eigenen Zeichnung das Fenster direkt im **Messbuch** auswählen. Unter **Brüstung vor Ort nachmessen** erscheint der aktive Aufnahmeort. Nach dem Rückweg **Nur Brüstung mit beiden Belegen vorschlagen** wählen, die Prüfgrenze für diese Messung eintragen und in der Vorschau das Häkchen bei „Setzen“ prüfen. Eine Übernahme ändert nur die ausgewählten Modellwerte. Die beiden originalen Beobachtungen bleiben an die Brüstungszeile gebunden. Wird eine davon später entfernt oder geändert, verliert die Zeile ihren geprüften Status. Eine eigene neue Messung beginnt über **Brüstung neu von Hand erfassen**. Die bisherige Reihe bleibt im Verlauf.

## Ein Geschoss in Abschnitten bearbeiten

Ordne die Räume im mobilen Projekt einem Geschoss unter. Öffne in SURVEY **Mobiles Aufmaß** und wähle das Geschoss oder einen Raum darin. Unter **Geschoss auswerten** legst du die Bezugsebene in PLAN und bei XYZ, PLY, LAS oder LAZ die gemeinsame Maßeinheit fest. Verwende die gemeinsame Einstellung nur, wenn die Dateien dieselbe Einheit haben. Für Aufnahmen mit unterschiedlichen Einheiten öffnest du die Räume einzeln. Prüfe die Quellen und bestätige die Verarbeitung.

SURVEY berechnet nacheinander neue oder geänderte Abschnitte. Fehlende Aufnahmen, nicht zugeordnete Bilder und noch offene Kontrollen bleiben am jeweiligen Raum sichtbar. **Nach diesem Ort pausieren** bewahrt die bis dahin berechneten Abschnitte. **Abbrechen** verwirft den laufenden Auftrag. Speichere den Fachentwurf, um später weiterzumachen. Öffne einen Abschnitt im Messlauf, wähle dort Passpunkte und unabhängige Kontrollen und prüfe die Geometrie, bevor du Bauteile übernimmst. Beim Raumwechsel bleiben die zugehörigen Eingaben erhalten. Ein bereits separat begonnener Einzelmesslauf muss vorher gesichert werden.

Die Zuordnung zum selben Geschoss liefert keine gemeinsame Lage. Dafür braucht jeder Raum einen geometrischen Bezug. Eine geänderte Dateiauswahl, eine andere Einheit oder der Wechsel der Bezugsebene verlangt eine erneute Berechnung des betroffenen Abschnitts. Ein geändertes Kontrollmaß muss erneut zugeordnet werden. Andere Abschnitte und bereits übernommene Bauteile bleiben getrennt.

Unter **Nachmessliste für dieses Geschoss** findest du die offenen Punkte aus den Aufnahmen und den bereits angelegten Bauteilen. Die Liste nennt bei Bedarf Bild und Videosekunde, fehlende Seiten, unklare Eckanschlüsse, Kontrollpunkte, abweichende Kontrollstrecken und die betroffene Öffnung. Ein Übergang wird zur Sichtprüfung vorgeschlagen, wenn benachbarte registrierte Seiten weniger als zwölf gemeinsame Bildpunkte haben. Das ist eine Orientierungshilfe. Ein Kontrollpunkt gehört außerhalb der Einpassung.

Wähle die Orte aus und speichere `survey.fieldlist.json`. Kennungen und Zeitangaben sind vertraulich. Übertrage die Datei lokal und öffne sie im selben Aufnahmestand auf dem Telefon über **Nachmessauftrag oder Liste öffnen**. Ein mit `G` bezeichneter Eintrag gehört zur jeweiligen Punktgruppe. `#` bezeichnet die laufende Nummer in der aktuellen Vorschau. Die Liste hat keine Freigabewirkung. Für die Brüstung eines bestimmten Fensters bleibt dessen eigener [Nachmessauftrag](#verdeckte-fensterbrüstung) erforderlich.

## Weitere Bauteile

Im räumlichen Aufmaß unter **Decken, Dächer, Treppen und sichtbare Anlagen** einen Vorschlag für jede belegte Teilfläche oder jedes sichtbare Gerät anlegen. Die Grundkante kann aus einer eingepassten Messfläche stammen. Kontrollkoordinaten separat eintragen. Das Formular verlangt Raum, Geschoss, sichtbare Grenzen, Quellen, Lageunsicherheit, Kontrollgrenze, Quermaß und Höhe mit eigenen Kontrollen. Ohne überprüfbare Angaben bleibt der Vorschlag offen. Verdeckte Anschlüsse, Leitungsverläufe und Schichten bleiben außerhalb der Messung.

| Typ | Geometrie im Vorschlag |
|---|---|
| Decke | Rechteckige Unterseite, gemessene Spannweite und Dicke |
| Dach | Eine ebene rechteckige Dachfläche mit horizontaler Traufe und gemessenem Anstieg Richtung B |
| Treppe | Gerader Lauf mit gleichmäßigen Steigungen, Austritt am oberen Podest und unabhängig bestätigter Anzahl |
| Gerät | Sichtbarer rechteckiger Geräteumriss mit nachgewiesener Tiefe und Höhe. Das gespeicherte Typkürzel bleibt `Anlage` |
| Heizkörper | A und B an der vorderen Unterkante, sichtbare Höhe und Tiefe jeweils mit unabhängiger Kontrolle |

Die 3D-Ansicht zeigt berechenbare Vorschläge. Eine Auswahl für die separate Datei verlangt die Prüfung der sichtbaren Grenzen. Fachliche Änderungen öffnen die Entscheidung erneut. Die Datei ist keine PLAN-Importbestätigung.

### Datenvertrag für survey.components.json

UTF-8-JSON mit `schemaVersion = kionov.survey-components/1`, `base` als SURVEY-Quellbezug, `modelId`, `frame = PLAN XYZ Z-up`, `unit = m`, `automaticApproval = false` und `items`. Jedes Element enthält die folgenden Daten.

- `proposal` enthält die dauerhafte `id`, `kind`, `room`, `level`, `visible`, Lagebelege `source` und `check`, `axis` und `holdout` als [Ax, Ay, Az, Bx, By] in m, `sigma_mm`, `tolerance_mm`, `width` und `height` mit `value` und `control` (je Beleg, mm, sigma in mm, optionaler Mobilbezug), gegebenenfalls `steps` und `steps_check`, `reference` als Messflächen-ID und Prüfwert sowie `decision` als lokaler Auswahlprüfwert.
- `geometry` enthält `length_m`, `width_m`, `height_m`, `angle_deg`, für Treppen `step_m` als [Auftritt, Steigung] und `faces` als Liste von vier XYZ-Punkten je Fläche. Die Breite zeigt in Richtung der um 90° gedrehten Achse A–B. Keine implizite Fortsetzung unsichtbarer Flächen.
- `measurement` enthält bei einer verknüpften Messfläche den Lauf, die Quelldaten ohne lokale Pfadliste und die Registrierung. Bei reiner Feldmessung ist das Feld null.

PLAN verarbeitet diese Datei noch nicht. Der bisherige Übergabevertrag für Wände und Öffnungen bleibt getrennt.

### Detailaufmaß und erweiterte Ausgabe

Lage und unabhängige Kontrolle zuerst in Metern eingeben. Die Detailreihen verwenden mm ab A im lokalen Achsensystem. Jede Ablesung hat einen eigenen Kontrollwert. Beide Reihen müssen für sich eine gültige Geometrie bilden. Die Vorschau folgt der Messung. Die Kontrolle verändert sie nicht.

- **Decke** und **Dach** unterstützen eine umlaufende Außenkontur und getrennte, innenliegende Durchbrüche. Ohne eigene Außenkontur gelten die gemessenen rechteckigen Grenzen. Am geneigten Dach geben U und V die Grundrisskoordinaten an. Als First und Traufe erscheinen die beobachteten Kanten am oberen und unteren Ende. Nur eine vollständig sichtbare, gerade Giebelgaube mit waagerechtem First und zwei gleich hohen Traufen ist als Aufbau erfasst.
- **Treppe** nimmt für einen geraden Lauf je Stufe die Station und die Höhe über A auf. Ein Podest wird ausdrücklich markiert. Jeder weitere Lauf erhält einen eigenen Bezug. Ohne Einzelreihe gilt das regelmäßige Modell mit unabhängig gezählter Stufenzahl.
- **Fassade** nimmt sichtbare Laibungen mit Station, Unterkante, Breite, Höhe und vorzeichenbehaftetem Versatz auf. Für seitlich versetzte Fassadenflächen je Abschnitt eine eigene Achse messen.
- **Leitung** erfasst einen geraden, sichtbaren, runden Abschnitt zwischen zwei gemessenen Achsenenden. Die sichtbare Länge wird gegen den Abstand der Endpunkte geprüft. Der Abschnitt hat offene Enden. Verdeckungen und Bögen unterbrechen die Erfassung.

Bei Detailreihen, Fassaden, Heizkörpern und Leitungen steht in `survey.components.json` die Version `kionov.survey-components/2`. `proposal.profiles` enthält die geordneten Mess- und Kontrollwerte in mm. `geometry.faces` und `geometry.triangles` bilden zusammen die Geometrie in m. `geometry.measured` enthält je nach Typ Konturen, Nettofläche der Grundfläche oder Dachhaut ohne Aufbauten, First- und Traufkanten, Einzelstufen oder sichtbare Achsen. Ältere Vorschläge behalten Version 1. Keine der beiden Versionen gilt als PLAN-Importbeleg.

Bei einem Heizkörper ist `proposal.kind` gleich `Heizkörper`. Die IFC4-Ausgabe verwendet `IfcSpaceHeater` mit `RADIATOR`. Ein allgemein erfasstes Gerät bleibt ein `IfcBuildingElementProxy`. Der Wechsel der Zuordnung behält Kennung und Messwerte und verlangt eine erneute Auswahl. Das Modell beschreibt den gemessenen Umriss. Heizleistung und verdeckte Anschlüsse werden nicht abgeleitet.

### Geneigte Messflächen

Die Einpassung sucht zusätzlich nach zusammenhängenden geneigten Flächen. Sie muss die unabhängigen Kontrollen bestanden haben. Der Nachweis verbindet die Stützpunkte mit den Gruppen der Aufnahme. Das 3D-Bild zeigt die Flächen im Kontext der Punkte. Der Winkel folgt aus Anstieg und waagerechtem Lauf. P95 bezeichnet den Abstand, den 95 Prozent der erfassten Stützpunkte zur angepassten Ebene höchstens haben. Die Rasterbelegung beschreibt die Stichprobe und belegt weder eine lückenlose Dachhaut noch die Lage des Firstes. Die Schätzung prüft die örtlichen Normalen, fordert Punkte in allen vier Randzonen und trennt durchgehende Lücken über 70 cm. Sehr flache oder steile Dächer, enge Abschnitte und schwach belegte Ränder können dabei entfallen. Sie lassen sich von Hand erfassen.

Über **Als Dach zur Kontrolle vorlegen** wird die beobachtete Ausdehnung zu einem eigenen Vorschlag. Die untere Kante ist zunächst der niedrigste erfasste Rand. Vor der Auswahl die tatsächliche Traufe und den First, die Abgrenzung des Bauteils, die Unsicherheiten und getrennte Kontrollbelege nachtragen. Eine gezielte Wandauswertung legt dabei keine anderen Dachvorschläge an. Die Ausgabe enthält bei einer solchen Fläche `measurement.incline` mit Achse, Breite, Anstieg, Neigung, Rasterbelegung, Restfehler und Stützpunktbezug. Die Messdaten bleiben von späteren Eingaben unterscheidbar.

### IFC4 als Referenz für weitere Bauteile

**IFC4 mit Messvorschlägen speichern** schreibt die ausgewählten, geprüften Oberflächen in `Bestandsflaechen.ifc` und die zugehörigen Eingaben in `survey.components.json`. Die Lage bleibt in PLAN XYZ in Metern. `IfcTriangulatedFaceSet` enthält dieselben Dreiecke und geteilten Vierecke wie die Prüfung, einschließlich der Ausschnitte. Leitungen erhalten keine erfundenen Endkappen. Das Merkmal `Closed` bleibt ungesetzt. Die Bauwerksstruktur verwendet das gemessene Geschoss. Die Bauteilarten Decke, Dach, Treppe und sichtbarer Rohrabschnitt werden als `IfcSlab`, `IfcRoof`, `IfcStair` und `IfcPipeSegment` geschrieben. Für Geräte und Fassaden ohne bestätigte Unterart bleibt die Klasse `IfcBuildingElementProxy`.

Die Produktkennung folgt deterministisch aus Projekt, Modell, IFC-Klasse und SURVEY-Kennung. `KIONOV_Survey` enthält die Kennung, Art, Lageunsicherheit und Prüfgrenze in mm und den SHA-256-Wert des kompakten JSON-Eintrags in `items`. Im JSON dokumentiert `ifc` Dateiname, IFC-Prüfwert, Kennungen und Dreieckszahlen. Die Rücklesung prüft Typ, Geschoss, Kennungen, Eigenschaften, Einheit, Platzierung, Knoten und Dreiecke. Ein vorhandenes Dateipaar wird nicht überschrieben. Nur der bestehende Austausch von Wänden und Öffnungen über `survey.candidates.json` und den zugehörigen PLAN-Beleg kann eine Übernahme in PLAN nachweisen.

## Mit dem KI-Agenten nachmessen

Im Modell beim Agenten **Aufnahme und Maße** wählen. Im räumlichen Aufmaß ist derselbe Dialog auch bei den Messflächen erreichbar. Beispielsweise „Was fehlt uns an der Ecke?“, „Die Brüstung bei F120 ist verdeckt, was soll ich vor Ort messen?“ oder „Sind für dieses Fenster beide Messungen da?“ eingeben. Die Auswahl der Wand oder der Öffnung bleibt der örtliche Bezug. Das Sprachmodell schlägt die Aufgabe vor. Die Anwendung löst die Kennung lokal auf und prüft, ob die Reihenfolge ab Wandanfang, das Bauteil, die Messungen und der aktive Ort zusammenpassen.

Für „Rekonstruiere das gesamte Erdgeschoss und zeige mir alle Stellen, an denen ich nachmessen muss“ werden die Räume und ihre offenen Punkte lokal ermittelt. Die Vorschau führt zur gemeinsamen Geschossauswahl. Der Auftrag startet erst nach Prüfung der Einstellungen. Bei nicht eindeutigem Geschoss ist eine Rückfrage nötig.

„Das linke Fenster“ beschreibt die Auswahl. „Fotografiere es von links“ bezeichnet den Standpunkt. Bei einer mehrdeutigen Auswahl fragt der KI-Agent nach. Eine Zahl mit Maßeinheit liefert keine Fensternummer. In der Vorschau bezeichnet der horizontale Abstand die Station ab Wandanfang.

Bei mehreren passenden Öffnungen erst das Ziel klären. Der Klick zum Speichern des Auftrags, das Laden eines Messpaares, die Bestätigung der Vorschau im Messbuch und die Übergabe sind getrennte Schritte. Die Schrägfläche kann der Agent als Dachentwurf vorlegen. Ein nicht erfasster Bereich bleibt offen. Der Agent erteilt keine Freigabe und versendet keine Nachmessaufträge. Die Übernahme in die Zeichnung lässt sich über den Bearbeitungsverlauf zurücknehmen.

Bei „Fragen“ erhält das eingestellte Sprachmodell den Fragetext mit ersetzten bekannten Objektkennungen, kurzen Gesprächskontext und allgemeine Angaben zur Auswahl. Die Aufmaßfunktion hängt weder Bilddateien noch Messtabellen an. Personenbezogene Angaben im eigenen Text vor dem Senden entfernen. Für die Bildauswertung im Modell gelten die dort einzeln angezeigten Datenquellen und Freigaben.
