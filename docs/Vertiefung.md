# KIONOV.survey · Vom PLAN-Projekt zum geprüften Bestand

## Der Auftrag an den KI-Agenten

„Erfasse den Südflügel mit den vorhandenen Fotos, dem Videorundgang und den drei Scans. Modelliere die Außenwände und Fenster. Lass die Treppe und meine fixierten Laibungen stehen. Zeige mir vor der Abfahrt, was noch fehlt.“

Die App öffnet den Grundstücksbezug, die vorhandenen Geschosse und die fixierten Elemente aus KIONOV.plan. Fehlt ein Bestand, beginnt sie mit einem leeren Projekt aus PLAN. Die Person markiert den Bereich und den beabsichtigten Verwendungszweck. Der KI-Agent erstellt eine Aufnahmeliste, startet die geeigneten Fachwerkzeuge und arbeitet so weit, wie die Quellen es zulassen.

## Drei eigenständige Aufnahmewege

| Start | Aufgabe des Agenten | Kontrollpunkt |
|---|---|---|
| Fotos | Orientierung und Kameradaten prüfen, unscharfe oder doppelte Bilder kennzeichnen, Überlappungen und Bildmerkmale auswerten, Kamerapositionen rekonstruieren, dichte lokale Geometrie aufbauen. | Kameraverbund und Abdeckung sichtbar machen. Ohne Maßreferenz oder anderweitig belegten Maßstab nur relative Geometrie. |
| Video | Zeitbasis und Dekodierung prüfen, gleichförmige Standbilder verwerfen, aus Bewegung und Bildinhalt nützliche Ansichten wählen. Abgedeckte und noch unbeobachtete Bereiche auf einer Kamerabahn zeigen. | Der Quellverweis führt zu Originaldatei, Darstellungszeitstempel und Bildausschnitt. Eine feste Bildrate darf nie still vorausgesetzt werden. |
| Laserscan | Stationen mit Transformationsangaben laden, für die Anzeige räumlich unterteilen, Überlappung und Einpassung prüfen, Ausreißer markieren und Originalpunkte zugänglich halten. | Unbekannte Einheit, ungeklärte Stationslage und ein um den Faktor 1.000 abweichender Maßstab verhindern die Zusammenführung. |

Für den Pilot mindestens eine JPEG-Serie, ein tatsächlich dekodierbares MP4-Video sowie E57 und eine dokumentierte XYZ-Datei verwenden. Das sind Testeingaben. Für HEIC, MOV, LAS, LAZ und PLY getrennte Testdaten und Decoderprüfungen einplanen. Container und Codec getrennt melden.

## Eine gemeinsame Geometrie

1. **Eingang.** Je Quelle Hash, Aufnahmezeit, Kamera oder Station, Lagebezug, Einheiten und Zugriff anlegen. Originale unverändert halten. Unbekannte Zeiten, Geräteparameter und Bezugssysteme sichtbar lassen. Personen und private Innenraumdaten vor gemeinsamer Ausgabe prüfen.
2. **Rekonstruktion.** Bildmerkmale verbinden, aus mehreren Ansichten Kameraposen und Geometrie ableiten, geeignete Ausschnitte verdichten. Eine Aufnahme ohne ausreichende Parallaxe darf als Bildbeleg, aber nicht als gesicherte Tiefe dienen.
3. **Registrierung.** Je Quelle getrennte Transformation nach PLAN speichern. Bei reinen Bildern Maßstab und Lage lösen. Bei metrischen Scans den Maßstab zunächst festhalten. Passpunkte räumlich verteilen, robuste Anpassung durchführen und große Restabweichungen am Quellpunkt zeigen. Wenn eine Station nicht sicher anschließt, bleibt sie separat.
4. **Unabhängige Kontrolle.** Anpassung und Kontrolle disjunkt halten. Kontrollpunkt-ID, Messart, Zeitpunkt, prüfende Person und Grenzwert je Zweck speichern. Getrennt nach Lage, Höhe und Abmessung auswerten. Anzahl, Median, 95. Perzentil bei ausreichender Stichprobe, Maximum und nicht beobachtete Bereiche dokumentieren. Eine kleine Stichprobe gilt nur für die geprüften Stellen.
5. **Bauteile erzeugen.** Der Geometriekern erkennt Ebenen, Schnitte und Begrenzungen. Der KI-Agent ordnet Kandidaten zu Geschossen, Räumen, Wänden, Öffnungen und ihren Trägerbauteilen. Ein Loch in einer Punktwolke kann eine Abschattung sein. Für eine Öffnung sind weitere Rand- oder Bildbelege erforderlich. Bestandsschrägen bleiben erhalten, solange eine Begradigung nicht beauftragt ist.
6. **Korrigieren.** Die Person kann Achsen drehen, Kanten versetzen, Kandidaten teilen, Türen und Fenster tauschen oder einen Vorschlag verwerfen. Ein sichtbarer Sperrpunkt am Element schützt manuelle Vorgaben. Die Korrektur eines Fensters muss unabhängig von späterer Arbeit an der gegenüberliegenden Wand rücknehmbar bleiben.
7. **Rückgabe.** Die Vorschau trennt neue, geänderte, gesperrte und ungeklärte Elemente. Übernahme als eine Transaktion mit stabiler Zuordnung zu PLAN. Für externe Partner geprüfte IFC-Objekte mit Geschoss, Lage, Wand-Öffnungs-Beziehung und separatem Quellenmanifest prüfen. Eine Prüfsumme allein ist kein Nutzungsrecht für das Originalfoto.

## Was an W-07 wirklich feststeht

| Eigenschaft | Zustand | Quelle oder nächste Aktion |
|---|---|---|
| Äußere Ebene | Durch Scan gestützt | S03 mit Ausschnitt und ursprünglichem Messbezug |
| Zuordnung zur Südfassade | Aus mehreren Ansichten abgeleitet | Foto 084 und V02 bei 01:14 |
| Innere Ebene | Offen | Aufnahme von innen mit gemeinsamen Referenzen ergänzen |
| Wanddicke | Offen | Erst nach Nachweis beider Begrenzungen oder einer geeigneten direkten Gesamtmessung übernehmen |
| Lage der Fensterlaibung | Teilweise erfasst | Tiefe und Bezugsfläche von beiden Seiten prüfen. Eine einzelne Laibungstiefe beschreibt nicht zwingend die gesamte Wanddicke. |
| Schichtaufbau | Unbekannt | Separater Bestandsbefund. Keine Materialzuweisung aus dem Fassadenfoto. |

Ein zweiter, unabhängiger Prüffall betrifft Raum 0.02. Das Modell zeigt 4,200 m, die Kontrollstrecke 4,218 m. Mit der fiktiven Projektgrenze von 10 mm überschreiten 18 mm Abweichung die Vorgabe. Bei der Nacharbeit bleibt der ursprüngliche Kontrollbefund erhalten. Wird er zum Anpassen verwendet, ist anschließend eine neue unabhängige Kontrolle erforderlich.

## Umsetzung im PLAN-Bestand

| Arbeitsgebiet | Vorarbeiten im PLAN-Quellstand | Nächster überprüfbarer Schritt |
|---|---|---|
| Bild und Video | Test/AUF-05, AUF-06, AUF-07 und AUF-08 | Einzelne Erprobungen zu Kamera, Bildfolge, Raumtiefe und Ausgleich in einen unterbrechbaren Auftrag überführen. |
| Laserscan | Test/AUF-09, AUF-11, AUF-14 und GPU-06 | Mehrere Stationen gemeinsam auswerten und belegte Wandflächen von allen Stationen in dieselbe Kandidatenliste überführen. Die bisherige Anleitung beschreibt eine Raumableitung aus dem Bezugsscan. |
| Quellen | Test/AUF-12 und KER-09 | Punktbereich, Videosekunde und Foto gleichzeitig an dieselbe Eigenschaft binden. |
| Prüfung | Test/AUF-16, KER-06 und KER-07 | Unabhängige Kontrollen, Sperren, Rücknahme und Auswirkungen im registrierten Gesamtmodell prüfen. |

Vor der Produktfreigabe je einen reinen Foto-, Video- und Scanfall sowie einen Mischfall an einem freigegebenen Referenzraum durchführen. Fehler getrennt nach Bauteiltyp und Aufnahmeweg protokollieren. Der Feldtest muss spiegelnde Flächen, dünne Rahmen, geschlossene Türen, verdeckte Wandteile und einen bewusst falschen Maßstab enthalten. Kein Modell darf bei fehlendem Maßstab als metrisch geprüft erscheinen.

## Technische Bezugspunkte

Die [COLMAP-Dokumentation](https://colmap.github.io/tutorial.html) dient als Vergleich für Kamerarekonstruktion und Verdichtung. [FFprobe](https://ffmpeg.org/ffprobe.html) ist ein Bezugspunkt für die Auswertung von Mediendateien. [libE57Format](https://github.com/asmaloney/libE57Format) ist eine mögliche Referenz für E57-Ein- und Ausgabe. Auswahl, Plattformtauglichkeit, Rechte und Einbindung sind noch offen.
